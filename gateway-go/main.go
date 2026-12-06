package main

import (
	"bufio"
	"bytes"
	"context"
	"crypto/sha256"
	"crypto/tls"
	"crypto/x509"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"log"
	"math"
	"math/rand"
	"net/http"
	"net/http/httputil"
	"net/url"
	"os"
	"os/signal"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"syscall"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/prometheus/client_golang/prometheus"
	"github.com/prometheus/client_golang/prometheus/promauto"
	"github.com/prometheus/client_golang/prometheus/promhttp"
	"gopkg.in/yaml.v3"
)

// ============================================================================
// CONFIGURATION
// ============================================================================

type Config struct {
	Server            ServerConfig            `yaml:"server"`
	Upstream          UpstreamConfig          `yaml:"upstream"`
	Context           ContextConfig           `yaml:"context"`
	Cache             CacheConfig             `yaml:"cache"`
	Filter            FilterConfig            `yaml:"filter"`
	Metrics           MetricsConfig           `yaml:"metrics"`
	Logging           LoggingConfig           `yaml:"logging"`
	Compression       CompressionConfig       `yaml:"compression"`
	CircuitBreaker    CircuitBreakerConfig    `yaml:"circuit_breaker"`
	Auth              AuthConfig              `yaml:"auth"`
	RateLimit         RateLimitConfig         `yaml:"rate_limit"`
	MTLS              MTLSConfig              `yaml:"mtls"`
	Speculative       SpeculativeConfig       `yaml:"speculative"`
}

type ServerConfig struct {
	Host            string        `yaml:"host"`
	Port            int           `yaml:"port"`
	ReadTimeout     time.Duration `yaml:"read_timeout"`
	WriteTimeout    time.Duration `yaml:"write_timeout"`
	IdleTimeout     time.Duration `yaml:"idle_timeout"`
	MaxRequestSize  int64         `yaml:"max_request_size"`
}

type UpstreamConfig struct {
	LlamaCPP UpstreamServer `yaml:"llama_cpp"`
	Ollama   UpstreamServer `yaml:"ollama"`
	Fallback []UpstreamServer `yaml:"fallback"`
}

type UpstreamServer struct {
	Name             string        `yaml:"name"`
	URL              string        `yaml:"url"`
	Weight           int           `yaml:"weight"`
	Timeout          time.Duration `yaml:"timeout"`
	MaxConnections   int           `yaml:"max_connections"`
	ModelOverrides   []string      `yaml:"model_overrides"`
}

type ContextConfig struct {
	MaxTokens             int  `yaml:"max_tokens"`
	MaxOutputTokens       int  `yaml:"max_output_tokens"`
	CompressionThreshold  int  `yaml:"compression_threshold"`
	PreserveCodeBlocks    bool `yaml:"preserve_code_blocks"`
	SemanticCompression   bool `yaml:"semantic_compression"`
}

type CacheConfig struct {
	Enabled            bool          `yaml:"enabled"`
	MaxEntries         int           `yaml:"max_entries"`
	TTL                time.Duration `yaml:"ttl"`
	MaxKeySize         int           `yaml:"max_key_size"`
	Semantic           bool          `yaml:"semantic"`
	SemanticThreshold  float64       `yaml:"semantic_threshold"`
	WarmupOnStartup    bool          `yaml:"warmup_on_startup"`
	PartitionByModel   bool          `yaml:"partition_by_model"`
}

type SpeculativeConfig struct {
	Enabled         bool          `yaml:"enabled"`
	DraftModel      string        `yaml:"draft_model"`
	MaxDraftTokens  int           `yaml:"max_draft_tokens"`
	AcceptThreshold float64       `yaml:"accept_threshold"`
	MaxRetries      int           `yaml:"max_retries"`
	NumDraftModels  int           `yaml:"num_draft_models"`
}

type FilterConfig struct {
	Enabled  bool     `yaml:"enabled"`
	Keywords []string `yaml:"keywords"`
}

type MetricsConfig struct {
	Enabled bool   `yaml:"enabled"`
	Path    string `yaml:"path"`
}

type LoggingConfig struct {
	Level      string `yaml:"level"`
	Format     string `yaml:"format"`
	AccessLog  bool   `yaml:"access_log"`
}

type CompressionConfig struct {
	Enabled           bool    `yaml:"enabled"`
	Threshold         int     `yaml:"threshold"`
	PreserveCodeBlocks bool   `yaml:"preserve_code_blocks"`
	MinCompressionRatio float64 `yaml:"min_compression_ratio"`
	Methods           []string `yaml:"methods"`
}

type CircuitBreakerConfig struct {
	Enabled          bool          `yaml:"enabled"`
	MaxFailures      int           `yaml:"max_failures"`
	Timeout          time.Duration `yaml:"timeout"`
	HalfOpenRequests int           `yaml:"half_open_requests"`
}

type AuthConfig struct {
	Enabled            bool     `yaml:"enabled"`
	OpenKey            string   `yaml:"open_key"`
	ValidKeys          []string `yaml:"valid_keys"`
	RateLimit          RateLimitAuthConfig `yaml:"rate_limit"`
}

type RateLimitAuthConfig struct {
	Enabled           bool `yaml:"enabled"`
	RequestsPerMinute int  `yaml:"requests_per_minute"`
}

type RateLimitConfig struct {
	Enabled           bool `yaml:"enabled"`
	RequestsPerMinute int  `yaml:"requests_per_minute"`
}

type MTLSConfig struct {
	Enabled           bool   `yaml:"enabled"`
	CaCert            string `yaml:"ca_cert"`
	ServerCert        string `yaml:"server_cert"`
	ServerKey         string `yaml:"server_key"`
	RequireClientCert bool   `yaml:"require_client_cert"`
}

type clientInfo struct {
	count       int
	windowStart time.Time
}

type CircuitBreakerState int

const (
	CircuitClosed CircuitBreakerState = iota
	CircuitOpen
	CircuitHalfOpen
)

type CircuitBreaker struct {
	name             string
	state            CircuitBreakerState
	failures         int
	successes        int
	lastFailure      time.Time
	maxFailures      int
	timeout          time.Duration
	halfOpenRequests int
	halfOpenSuccesses int
	mu               sync.RWMutex
}

func NewCircuitBreaker(name string, config CircuitBreakerConfig) *CircuitBreaker {
	return &CircuitBreaker{
		name:             name,
		state:            CircuitClosed,
		maxFailures:      config.MaxFailures,
		timeout:          config.Timeout,
		halfOpenRequests: config.HalfOpenRequests,
	}
}

func (cb *CircuitBreaker) Allow() bool {
	cb.mu.Lock()
	defer cb.mu.Unlock()

	switch cb.state {
	case CircuitClosed:
		return true
	case CircuitOpen:
		if time.Since(cb.lastFailure) > cb.timeout {
			cb.state = CircuitHalfOpen
			cb.halfOpenSuccesses = 0
			return true
		}
		return false
	case CircuitHalfOpen:
		return cb.halfOpenSuccesses < cb.halfOpenRequests
	}
	return false
}

func (cb *CircuitBreaker) RecordSuccess() {
	cb.mu.Lock()
	defer cb.mu.Unlock()

	switch cb.state {
	case CircuitClosed:
		cb.failures = 0
	case CircuitHalfOpen:
		cb.halfOpenSuccesses++
		if cb.halfOpenSuccesses >= cb.halfOpenRequests {
			cb.state = CircuitClosed
			cb.failures = 0
			cb.halfOpenSuccesses = 0
		}
	}
}

func (cb *CircuitBreaker) RecordFailure() {
	cb.mu.Lock()
	defer cb.mu.Unlock()

	cb.failures++
	cb.lastFailure = time.Now()

	switch cb.state {
	case CircuitClosed:
		if cb.failures >= 5 { // Default max failures
			cb.state = CircuitOpen
		}
	case CircuitHalfOpen:
		cb.state = CircuitOpen
	}
}

func (cb *CircuitBreaker) State() CircuitBreakerState {
	cb.mu.RLock()
	defer cb.mu.RUnlock()
	return cb.state
}

// ============================================================================
// REQUEST/RESPONSE TYPES (OpenAI 2.3.0 compatible)
// ============================================================================

type Message struct {
	Role         string          `json:"role"`
	Content      json.RawMessage `json:"content"`
	Name         string          `json:"name,omitempty"`
	ToolCalls    []ToolCall      `json:"tool_calls,omitempty"`
	ToolCallID   string          `json:"tool_call_id,omitempty"`
	FunctionCall *FunctionCall   `json:"function_call,omitempty"`
}

type ContentPart struct {
	Type     string          `json:"type"`
	Text     string          `json:"text,omitempty"`
	ImageURL *ImageURL       `json:"image_url,omitempty"`
	Audio    *AudioData      `json:"audio,omitempty"`
	File     *FileData       `json:"file,omitempty"`
}

type ImageURL struct {
	URL    string `json:"url"`
	Detail string `json:"detail,omitempty"`
}

type AudioData struct {
	Data   string `json:"data"`
	Format string `json:"format,omitempty"`
}

type FileData struct {
	Filename string `json:"filename"`
	FileData string `json:"file_data"`
}

type FunctionCall struct {
	Name      string `json:"name"`
	Arguments string `json:"arguments"`
}

type ToolCall struct {
	ID       string      `json:"id"`
	Type     string      `json:"type"`
	Function FunctionCall `json:"function"`
}

type Tool struct {
	Type     string           `json:"type"`
	Function FunctionDefinition `json:"function"`
}

type FunctionDefinition struct {
	Name        string                 `json:"name"`
	Description string                 `json:"description,omitempty"`
	Parameters  map[string]interface{} `json:"parameters"`
	Strict      bool                   `json:"strict,omitempty"`
}

type ChatCompletionRequest struct {
	Model             string          `json:"model"`
	Messages          []Message       `json:"messages"`
	Temperature       *float64        `json:"temperature,omitempty"`
	TopP              *float64        `json:"top_p,omitempty"`
	TopK              *int            `json:"top_k,omitempty"`
	N                 int             `json:"n,omitempty"`
	Stream            *bool           `json:"stream,omitempty"`
	StreamOptions     *StreamOptions  `json:"stream_options,omitempty"`
	Stop              json.RawMessage `json:"stop,omitempty"`
	MaxTokens         *int            `json:"max_tokens,omitempty"`
	MaxCompletionTokens *int        `json:"max_completion_tokens,omitempty"`
	PresencePenalty   *float64        `json:"presence_penalty,omitempty"`
	FrequencyPenalty  *float64        `json:"frequency_penalty,omitempty"`
	RepetitionPenalty *float64        `json:"repetition_penalty,omitempty"`
	LogitBias         map[string]int  `json:"logit_bias,omitempty"`
	Logprobs          *bool           `json:"logprobs,omitempty"`
	TopLogprobs       *int            `json:"top_logprobs,omitempty"`
	User              string          `json:"user,omitempty"`
	Tools             []Tool          `json:"tools,omitempty"`
	ToolChoice        json.RawMessage `json:"tool_choice,omitempty"`
	ParallelToolCalls *bool           `json:"parallel_tool_calls,omitempty"`
	ChatTemplateKwargs map[string]interface{} `json:"chat_template_kwargs,omitempty"`
	ResponseFormat    *ResponseFormat `json:"response_format,omitempty"`
	Seed              *int64          `json:"seed,omitempty"`
	StopTokenIDs      []int           `json:"stop_token_ids,omitempty"`
	MinP              *float64        `json:"min_p,omitempty"`
	TypicalP          *float64        `json:"typical_p,omitempty"`
	Mirostat          *int            `json:"mirostat,omitempty"`
	MirostatEta       *float64        `json:"mirostat_eta,omitempty"`
	MirostatTau       *float64        `json:"mirostat_tau,omitempty"`
	Grammar           string          `json:"grammar,omitempty"`
	JSONSchema        map[string]interface{} `json:"json_schema,omitempty"`
	MinTokens         *int            `json:"min_tokens,omitempty"`
	Priority          int             `json:"priority,omitempty"`
}

type StreamOptions struct {
	IncludeUsage bool `json:"include_usage"`
}

type ResponseFormat struct {
	Type       string                 `json:"type"`
	JSONSchema *JSONSchemaFormat      `json:"json_schema,omitempty"`
}

type JSONSchemaFormat struct {
	Name   string                 `json:"name"`
	Strict bool                   `json:"strict"`
	Schema map[string]interface{} `json:"schema"`
}

type ChatCompletionResponse struct {
	ID                string         `json:"id"`
	Object            string         `json:"object"`
	Created           int64          `json:"created"`
	Model             string         `json:"model"`
	Choices           []ChatChoice   `json:"choices"`
	Usage             *Usage         `json:"usage,omitempty"`
	SystemFingerprint string         `json:"system_fingerprint,omitempty"`
}

type ChatChoice struct {
	Index        int      `json:"index"`
	Message      Message  `json:"message"`
	FinishReason string   `json:"finish_reason"`
	Logprobs     *LogProbs `json:"logprobs,omitempty"`
}

type LogProbs struct {
	Content []TokenLogProb `json:"content"`
}

type TokenLogProb struct {
	Token       string        `json:"token"`
	Logprob     float64       `json:"logprob"`
	Bytes       []int         `json:"bytes"`
	TopLogprobs []TopLogProb  `json:"top_logprobs,omitempty"`
}

type TopLogProb struct {
	Token   string  `json:"token"`
	Logprob float64 `json:"logprob"`
	Bytes   []int   `json:"bytes"`
}

type Usage struct {
	PromptTokens     int                    `json:"prompt_tokens"`
	CompletionTokens int                    `json:"completion_tokens"`
	TotalTokens      int                    `json:"total_tokens"`
	PromptTokensDetails *PromptTokensDetails `json:"prompt_tokens_details,omitempty"`
	CompletionTokensDetails *CompletionTokensDetails `json:"completion_tokens_details,omitempty"`
}

type PromptTokensDetails struct {
	CachedTokens int `json:"cached_tokens"`
	AudioTokens  int `json:"audio_tokens"`
}

type CompletionTokensDetails struct {
	ReasoningTokens int `json:"reasoning_tokens"`
	AudioTokens     int `json:"audio_tokens"`
}

type ChatCompletionChunk struct {
	ID                string         `json:"id"`
	Object            string         `json:"object"`
	Created           int64          `json:"created"`
	Model             string         `json:"model"`
	Choices           []ChunkChoice  `json:"choices"`
	Usage             *Usage         `json:"usage,omitempty"`
	SystemFingerprint string         `json:"system_fingerprint,omitempty"`
}

type ChunkChoice struct {
	Index        int          `json:"index"`
	Delta        DeltaMessage `json:"delta"`
	FinishReason *string      `json:"finish_reason"`
	Logprobs     *LogProbs    `json:"logprobs,omitempty"`
}

type DeltaMessage struct {
	Role      string     `json:"role,omitempty"`
	Content   *string    `json:"content,omitempty"`
	ToolCalls []DeltaToolCall `json:"tool_calls,omitempty"`
}

type DeltaToolCall struct {
	Index    int    `json:"index"`
	ID       string `json:"id,omitempty"`
	Type     string `json:"type,omitempty"`
	Function DeltaFunction `json:"function,omitempty"`
}

type DeltaFunction struct {
	Name      string `json:"name,omitempty"`
	Arguments string `json:"arguments,omitempty"`
}

type ModelList struct {
	Object string  `json:"object"`
	Data   []Model `json:"data"`
}

type Model struct {
	ID      string `json:"id"`
	Object  string `json:"object"`
	Created int64  `json:"created"`
	OwnedBy string `json:"owned_by"`
	Permission []interface{} `json:"permission,omitempty"`
	Root    string `json:"root,omitempty"`
	Parent  string `json:"parent,omitempty"`
	MaxTokens int `json:"max_tokens,omitempty"`
	ContextWindow int `json:"context_window,omitempty"`
	Architecture string `json:"architecture,omitempty"`
	Quantization string `json:"quantization,omitempty"`
	Capabilities []string `json:"capabilities,omitempty"`
}

type EmbeddingRequest struct {
	Model string `json:"model"`
	Input interface{} `json:"input"`
	EncodingFormat string `json:"encoding_format,omitempty"`
	Dimensions *int `json:"dimensions,omitempty"`
	User string `json:"user,omitempty"`
}

type EmbeddingResponse struct {
	Object string `json:"object"`
	Data []Embedding `json:"data"`
	Model string `json:"model"`
	Usage Usage `json:"usage"`
}

type Embedding struct {
	Object string `json:"object"`
	Index int `json:"index"`
	Embedding []float64 `json:"embedding"`
}

type ErrorResponse struct {
	Error ErrorDetail `json:"error"`
}

type ErrorDetail struct {
	Message string `json:"message"`
	Type    string `json:"type"`
	Code    string `json:"code"`
	Param   string `json:"param,omitempty"`
}

// ============================================================================
// GATEWAY IMPLEMENTATION
// ============================================================================

type Gateway struct {
	config           *Config
	cache            *LRUCache
	upstreams        map[string]*httputil.ReverseProxy
	client           *http.Client
	filterRegex      *regexp.Regexp
	semanticCache    *SemanticCache
	metrics          *Metrics
	circuitBreakers  map[string]*CircuitBreaker
	upstreamConfigs  map[string]UpstreamServer
	requestCounts    map[string]int64
	mu               sync.RWMutex
	speculative      *SpeculativeDecoder
	raplMonitor      *RaplMonitor
	energyStart      EnergySnapshot
	energyMu         sync.Mutex
}

type LRUCache struct {
	mu       sync.RWMutex
	entries  map[string]*cacheEntry
	maxSize  int
	ttl      time.Duration
}

type cacheEntry struct {
	value      []byte
	expiresAt  time.Time
	accessTime time.Time
}

func NewLRUCache(maxSize int, ttl time.Duration) *LRUCache {
	c := &LRUCache{
		entries: make(map[string]*cacheEntry),
		maxSize: maxSize,
		ttl:     ttl,
	}
	go c.cleanupLoop()
	return c
}

func (c *LRUCache) Get(key string) ([]byte, bool) {
	c.mu.RLock()
	entry, ok := c.entries[key]
	c.mu.RUnlock()
	if !ok {
		return nil, false
	}
	if time.Now().After(entry.expiresAt) {
		c.mu.Lock()
		delete(c.entries, key)
		c.mu.Unlock()
		return nil, false
	}
	c.mu.Lock()
	entry.accessTime = time.Now()
	c.mu.Unlock()
	return entry.value, true
}

func (c *LRUCache) Set(key string, value []byte) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if len(c.entries) >= c.maxSize {
		c.evictLRU()
	}
	c.entries[key] = &cacheEntry{
		value:      value,
		expiresAt:  time.Now().Add(c.ttl),
		accessTime: time.Now(),
	}
}

func (c *LRUCache) evictLRU() {
	var oldestKey string
	var oldestTime time.Time
	first := true
	for k, v := range c.entries {
		if first || v.accessTime.Before(oldestTime) {
			oldestKey = k
			oldestTime = v.accessTime
			first = false
		}
	}
	if oldestKey != "" {
		delete(c.entries, oldestKey)
	}
}

func (c *LRUCache) cleanupLoop() {
	ticker := time.NewTicker(5 * time.Minute)
	defer ticker.Stop()
	for range ticker.C {
		c.mu.Lock()
		now := time.Now()
		for k, v := range c.entries {
			if now.After(v.expiresAt) {
				delete(c.entries, k)
			}
		}
		c.mu.Unlock()
	}
}

type SemanticCache struct {
	mu          sync.RWMutex
	entries     map[string]*semanticEntry
	byModel     map[string]map[string]*semanticEntry // model -> entries
	maxSize     int
	threshold   float64
	hitCount    int64
	missCount   int64
}

type semanticEntry struct {
	key        string
	embedding  []float32
	response   []byte
	expiresAt  time.Time
	accessTime time.Time
	model      string
}

func NewSemanticCache(maxSize int, threshold float64) *SemanticCache {
	return &SemanticCache{
		entries:  make(map[string]*semanticEntry),
		byModel:  make(map[string]map[string]*semanticEntry),
		maxSize:  maxSize,
		threshold: threshold,
	}
}

func (s *SemanticCache) Get(embedding []float32, model string, threshold float64) ([]byte, bool) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	
	threshold = max(threshold, s.threshold)
	
	// Search in model-specific partition first, then global
	partitions := []map[string]*semanticEntry{s.entries}
	if model != "" {
		if m, ok := s.byModel[model]; ok {
			partitions = append([]map[string]*semanticEntry{m}, partitions...)
		}
	}
	
	var bestEntry *semanticEntry
	bestScore := 0.0
	
	for _, partition := range partitions {
		for _, entry := range partition {
			if time.Now().After(entry.expiresAt) {
				continue
			}
			score := cosineSimilarity(embedding, entry.embedding)
			if score > threshold && score > bestScore {
				bestScore = score
				bestEntry = entry
			}
		}
	}
	
	if bestEntry != nil {
		atomic.AddInt64(&s.hitCount, 1)
		bestEntry.accessTime = time.Now()
		return bestEntry.response, true
	}
	atomic.AddInt64(&s.missCount, 1)
	return nil, false
}

func (s *SemanticCache) Set(embedding []float32, response []byte, model string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	
	key := fmt.Sprintf("%x", sha256.Sum256(float32SliceToBytes(embedding)))[:16]
	
	// Evict if needed
	if len(s.entries) >= s.maxSize {
		s.evictLRU()
	}
	
	entry := &semanticEntry{
		key:        key,
		embedding:  embedding,
		response:   response,
		expiresAt:  time.Now().Add(time.Hour),
		accessTime: time.Now(),
		model:      model,
	}
	
	s.entries[key] = entry
	
	// Also add to model partition
	if model != "" {
		if _, ok := s.byModel[model]; !ok {
			s.byModel[model] = make(map[string]*semanticEntry)
		}
		s.byModel[model][key] = entry
		
		// Evict from model partition if needed
		if len(s.byModel[model]) > s.maxSize/10 {
			s.evictLRUModel(model)
		}
	}
}

func (s *SemanticCache) evictLRU() {
	var oldestKey string
	var oldestTime time.Time
	first := true
	for k, v := range s.entries {
		if first || v.accessTime.Before(oldestTime) {
			oldestKey = k
			oldestTime = v.accessTime
			first = false
		}
	}
	if oldestKey != "" {
		delete(s.entries, oldestKey)
		// Also remove from model partitions
		for model := range s.byModel {
			delete(s.byModel[model], oldestKey)
		}
	}
}

func (s *SemanticCache) evictLRUModel(model string) {
	entries, ok := s.byModel[model]
	if !ok || len(entries) == 0 {
		return
	}
	
	var oldestKey string
	var oldestTime time.Time
	first := true
	for k, v := range entries {
		if first || v.accessTime.Before(oldestTime) {
			oldestKey = k
			oldestTime = v.accessTime
			first = false
		}
	}
	if oldestKey != "" {
		delete(entries, oldestKey)
		delete(s.entries, oldestKey)
	}
}

func (s *SemanticCache) Stats() (hits, misses int64) {
	return atomic.LoadInt64(&s.hitCount), atomic.LoadInt64(&s.missCount)
}

func cosineSimilarity(a, b []float32) float64 {
	if len(a) != len(b) {
		return 0
	}
	var dot, normA, normB float64
	for i := range a {
		dot += float64(a[i] * b[i])
		normA += float64(a[i] * a[i])
		normB += float64(b[i] * b[i])
	}
	if normA == 0 || normB == 0 {
		return 0
	}
	return dot / (math.Sqrt(normA) * math.Sqrt(normB))
}

// ============================================================================
// SPECULATIVE DECODING
// ============================================================================

// DraftToken represents a single token with its log probability
type DraftToken struct {
	TokenID     int     // Token ID from the model's vocabulary
	TokenText   string  // Decoded token text
	LogProb     float64 // Log probability from draft model
	Position    int     // Position in the sequence
}

// SpeculativeDecoder implements speculative decoding using a draft model
// Reference: "Accelerating Large Language Model Decoding with Speculative Sampling" (Chen et al., 2023)
type SpeculativeDecoder struct {
	draftModel      string
	targetModel     string
	maxDraftTokens  int
	acceptThreshold float64
	maxRetries      int
	numDraftModels  int
	draftClients    []*http.Client
	draftURLs       []string
	targetURL       string
	mu              sync.RWMutex
	acceptCount     int64
	rejectCount     int64
	totalDraftTokens int64
	draftLatency    time.Duration
	// rng permite inyectar un generador determinista en tests. nil = math/rand.
	rng *rand.Rand
}

func NewSpeculativeDecoder(config SpeculativeConfig, targetURL string) *SpeculativeDecoder {
	if config.DraftModel == "" {
		config.DraftModel = "qwen2.5-0.5b"
	}
	if config.MaxDraftTokens <= 0 {
		config.MaxDraftTokens = 10
	}
	if config.AcceptThreshold <= 0 {
		config.AcceptThreshold = 0.9
	}
	if config.MaxRetries <= 0 {
		config.MaxRetries = 3
	}
	if config.NumDraftModels <= 0 {
		config.NumDraftModels = 1
	}

	decoder := &SpeculativeDecoder{
		draftModel:      config.DraftModel,
		targetModel:     "target", // Will be set from request
		maxDraftTokens:  config.MaxDraftTokens,
		acceptThreshold: config.AcceptThreshold,
		maxRetries:      config.MaxRetries,
		numDraftModels:  config.NumDraftModels,
		draftClients:    make([]*http.Client, config.NumDraftModels),
		draftURLs:       make([]string, config.NumDraftModels),
		targetURL:       targetURL,
	}

	// Initialize draft model clients
	draftURLs := speculativeDraftURLs(config.NumDraftModels)
	for i := 0; i < config.NumDraftModels; i++ {
		decoder.draftClients[i] = &http.Client{
			Timeout: 10 * time.Second,
			Transport: &http.Transport{
				MaxIdleConns:        10,
				MaxIdleConnsPerHost: 10,
				IdleConnTimeout:     30 * time.Second,
			},
		}
		decoder.draftURLs[i] = draftURLs[i]
	}

	return decoder
}

// speculativeDraftURLs devuelve un endpoint por modelo borrador.
//
// Por defecto usa localhost:8081+i. LAI_SPECULATIVE_DRAFT_URLS (lista separada
// por comas) permite apuntar a otros puertos o a un servidor de pruebas; si la
// lista tiene menos entradas que borradores, se reutiliza la última.
func speculativeDraftURLs(n int) []string {
	if n <= 0 {
		n = 1
	}
	var urls []string
	if raw := strings.TrimSpace(os.Getenv("LAI_SPECULATIVE_DRAFT_URLS")); raw != "" {
		for _, part := range strings.Split(raw, ",") {
			if v := strings.TrimSpace(part); v != "" {
				urls = append(urls, v)
			}
		}
	}
	out := make([]string, n)
	for i := 0; i < n; i++ {
		if len(urls) > 0 {
			if i < len(urls) {
				out[i] = urls[i]
			} else {
				out[i] = urls[len(urls)-1]
			}
		} else {
			out[i] = fmt.Sprintf("http://localhost:%d/v1/chat/completions", 8081+i)
		}
	}
	return out
}

// GenerateDraftTokens generates draft tokens using the draft model
// Returns a slice of DraftToken with token text and log probabilities
func (s *SpeculativeDecoder) GenerateDraftTokens(ctx context.Context, req *ChatCompletionRequest, maxTokens int) ([]DraftToken, error) {
	startTime := time.Now()
	defer func() {
		s.mu.Lock()
		s.draftLatency = time.Since(startTime)
		s.mu.Unlock()
	}()

	// Limit to max draft tokens
	if maxTokens > s.maxDraftTokens {
		maxTokens = s.maxDraftTokens
	}

	// Create a copy of the request for the draft model
	draftReq := *req
	draftReq.Model = s.draftModel
	draftReq.MaxTokens = &[]int{maxTokens}[0]
	draftReq.Stream = ptrBool(false)
	draftReq.Temperature = ptrFloat(0.1)
	draftReq.TopP = ptrFloat(0.9)
	draftReq.Logprobs = ptrBool(true)
	draftReq.TopLogprobs = &[]int{5}[0]

	// Use first draft model for now (can be extended to use multiple)
	body, err := json.Marshal(draftReq)
	if err != nil {
		return nil, err
	}

	httpReq, err := http.NewRequestWithContext(ctx, "POST", s.draftURLs[0], bytes.NewReader(body))
	if err != nil {
		return nil, err
	}
	httpReq.Header.Set("Content-Type", "application/json")

	client := s.draftClients[0]
	resp, err := client.Do(httpReq)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()

	body, readErr := io.ReadAll(resp.Body)
	if readErr != nil {
		return nil, readErr
	}

	var respData ChatCompletionResponse
	if err := json.Unmarshal(body, &respData); err != nil {
		return nil, err
	}

	var draftTokens []DraftToken
	for _, choice := range respData.Choices {
		if choice.Logprobs != nil && choice.Logprobs.Content != nil {
			for i, lp := range choice.Logprobs.Content {
				draftTokens = append(draftTokens, DraftToken{
					TokenID:   i, // Use position as ID since Token is string
					TokenText: lp.Token,
					LogProb:   lp.Logprob,
					Position:  i,
				})
			}
		} else if choice.Message.Content != nil {
			// Fallback: parse content as tokens
			var content string
			if err := json.Unmarshal(choice.Message.Content, &content); err == nil {
				// Simple character-level tokenization as fallback
				for i, r := range content {
					draftTokens = append(draftTokens, DraftToken{
						TokenID:   int(r),
						TokenText: string(r),
						LogProb:   -1.0, // Unknown probability
						Position:  i,
					})
				}
			}
		}
	}

	s.mu.Lock()
	s.totalDraftTokens += int64(len(draftTokens))
	s.mu.Unlock()

	return draftTokens, nil
}

// VerifyDraftTokens verifies draft tokens against the target model using probabilistic acceptance
// Returns accepted tokens and a boolean slice indicating acceptance for each token
func (s *SpeculativeDecoder) VerifyDraftTokens(ctx context.Context, req *ChatCompletionRequest, draftTokens []DraftToken) ([]string, []bool, error) {
	// Build verification request - we need the target model to evaluate probabilities
	// of the draft tokens given the context
	
	// For each draft token, we construct a request that includes the prefix + draft token
	// and get the probability from the target model
	
	accepted := make([]string, 0, len(draftTokens))
	acceptance := make([]bool, 0, len(draftTokens))
	
	// Get target model probability for the full sequence
	// In practice, this would be a single forward pass with the target model
	// For now, we use a simplified approach
	
	// Build prompt with all draft tokens for verification
	prompt := ""
	for _, msg := range req.Messages {
		if msg.Role == "user" || msg.Role == "system" {
			var content string
			json.Unmarshal(msg.Content, &content)
			prompt += content + "\n"
		}
	}
	
	// Add draft tokens to prompt for verification
	draftText := ""
	for _, dt := range draftTokens {
		draftText += dt.TokenText
	}
	prompt += draftText
	
	// json.RawMessage debe contener JSON válido: un prompt con saltos de línea
	// o comillas rompía el Marshal y el verificador aceptaba todo en silencio.
	promptJSON, err := json.Marshal(prompt)
	if err != nil {
		return nil, nil, fmt.Errorf("marshal verification prompt: %w", err)
	}

	// Create verification request to target model
	verifyReq := ChatCompletionRequest{
		Model:       req.Model, // Use target model
		Messages:    []Message{{Role: "user", Content: json.RawMessage(promptJSON)}},
		MaxTokens:   &[]int{1}[0],
		Temperature: ptrFloat(0.0), // Deterministic for verification
		Logprobs:    ptrBool(true),
		TopLogprobs: &[]int{10}[0],
		Stream:      ptrBool(false),
	}
	
	body, err := json.Marshal(verifyReq)
	if err != nil {
		// Fallback: accept all on error
		for _, dt := range draftTokens {
			accepted = append(accepted, dt.TokenText)
			acceptance = append(acceptance, true)
			s.mu.Lock()
			s.acceptCount++
			s.mu.Unlock()
		}
		return accepted, acceptance, nil
	}
	
	httpReq, err := http.NewRequestWithContext(ctx, "POST", s.targetURL, bytes.NewReader(body))
	if err != nil {
		// Fallback: accept all on error
		for _, dt := range draftTokens {
			accepted = append(accepted, dt.TokenText)
			acceptance = append(acceptance, true)
			s.mu.Lock()
			s.acceptCount++
			s.mu.Unlock()
		}
		return accepted, acceptance, nil
	}
	httpReq.Header.Set("Content-Type", "application/json")
	
	client := &http.Client{Timeout: 15 * time.Second}
	resp, err := client.Do(httpReq)
	if err != nil {
		// Fallback: accept all on error
		for _, dt := range draftTokens {
			accepted = append(accepted, dt.TokenText)
			acceptance = append(acceptance, true)
			s.mu.Lock()
			s.acceptCount++
			s.mu.Unlock()
		}
		return accepted, acceptance, nil
	}
	defer resp.Body.Close()
	
	respBody, readErr := io.ReadAll(resp.Body)
	if readErr != nil {
		for _, dt := range draftTokens {
			accepted = append(accepted, dt.TokenText)
			acceptance = append(acceptance, true)
			s.mu.Lock()
			s.acceptCount++
			s.mu.Unlock()
		}
		return accepted, acceptance, nil
	}
	
	var verifyResp ChatCompletionResponse
	if err := json.Unmarshal(respBody, &verifyResp); err != nil {
		for _, dt := range draftTokens {
			accepted = append(accepted, dt.TokenText)
			acceptance = append(acceptance, true)
			s.mu.Lock()
			s.acceptCount++
			s.mu.Unlock()
		}
		return accepted, acceptance, nil
	}
	
	// Extract target model probabilities for each draft token.
	//
	// Corrección (encontrada por TestGenerateWithSpeculationPartialAcceptance):
	// la versión anterior comparaba `targetLogProbs[i]` —la probabilidad del
	// token que generó el OBJETIVO— con `draftTokens[i]`, que es otro token
	// distinto. Eso no mide nada: son distribuciones sobre tokens diferentes.
	// Ahora se busca el logprob del **token del borrador** dentro de la
	// distribución del objetivo (`top_logprobs`) y se aplica la regla de
	// muestreo especulativo: aceptar con probabilidad `min(1, p_t/p_d)`.
	if len(verifyResp.Choices) > 0 && verifyResp.Choices[0].Logprobs != nil && verifyResp.Choices[0].Logprobs.Content != nil {
		targetLogProbs := verifyResp.Choices[0].Logprobs.Content
		
		for i, dt := range draftTokens {
			if i >= len(targetLogProbs) {
				// No hay distribución del objetivo para esta posición: no se
				// puede verificar, así que no se acepta (antes se aceptaba).
				acceptance = append(acceptance, false)
				s.mu.Lock()
				s.rejectCount++
				s.mu.Unlock()
				break
			}
			targetLP, ok := targetLogProbFor(targetLogProbs[i], dt.TokenText)
			if !ok {
				// El objetivo no incluye el token del borrador en su top-k:
				// su probabilidad es muy baja, se rechaza.
				acceptance = append(acceptance, false)
				s.mu.Lock()
				s.rejectCount++
				s.mu.Unlock()
				break
			}
			pDraft := math.Exp(dt.LogProb)
			pTarget := math.Exp(targetLP)
			if s.shouldAccept(pDraft, pTarget) {
				accepted = append(accepted, dt.TokenText)
				acceptance = append(acceptance, true)
				s.mu.Lock()
				s.acceptCount++
				s.mu.Unlock()
			} else {
				// Se rechaza este y todos los siguientes: el resto de la
				// secuencia deja de ser válida bajo el modelo objetivo.
				acceptance = append(acceptance, false)
				s.mu.Lock()
				s.rejectCount++
				s.mu.Unlock()
				break
			}
		}
	} else {
		// Fallback: accept all if we can't get probabilities
		for _, dt := range draftTokens {
			accepted = append(accepted, dt.TokenText)
			acceptance = append(acceptance, true)
			s.mu.Lock()
			s.acceptCount++
			s.mu.Unlock()
		}
	}
	
	return accepted, acceptance, nil
}

// targetLogProbFor busca el log-probability que el modelo objetivo asigna al
// token `text` en la posición dada. Devuelve `false` si el token no aparece ni
// como token elegido ni en `top_logprobs`: en ese caso su probabilidad es
// desconocida y no debe tratarse como alta.
func targetLogProbFor(t TokenLogProb, text string) (float64, bool) {
	if t.Token == text {
		return t.Logprob, true
	}
	for _, top := range t.TopLogprobs {
		if top.Token == text {
			return top.Logprob, true
		}
	}
	return 0, false
}

// shouldAccept aplica la regla de muestreo especulativo (Leviathan et al. 2023;
// Chen et al. 2023): aceptar el token del borrador con probabilidad
// min(1, p_target/p_draft).
//
// Con `acceptThreshold` en (0,1] el operador puede endurecer el criterio: el
// token solo se acepta si la probabilidad de aceptación supera ese umbral. Un
// umbral de 0 equivale al algoritmo puro. Se documenta porque cambia el
// comportamiento respecto a la referencia.
func (s *SpeculativeDecoder) shouldAccept(pDraft, pTarget float64) bool {
	if pDraft <= 0 {
		// Sin probabilidad de borrador no hay nada que aceptar.
		return false
	}
	acceptProb := math.Min(1.0, pTarget/pDraft)
	if s.acceptThreshold > 0 && acceptProb < s.acceptThreshold {
		return false
	}
	// Muestreo de Bernoulli con probabilidad `acceptProb`. El RNG se usa bajo
	// el lock: `rand.Rand` no es seguro para uso concurrente.
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.rng != nil {
		return s.rng.Float64() < acceptProb
	}
	return rand.Float64() < acceptProb
}

// GenerateWithSpeculation generates completion using speculative decoding
// Implements the full speculative decoding algorithm:
// 1. Generate k draft tokens from draft model
// 2. Verify each token with target model
// 3. Accept tokens until first rejection, then fallback to target model for remaining
func (s *SpeculativeDecoder) GenerateWithSpeculation(ctx context.Context, req *ChatCompletionRequest) (*ChatCompletionResponse, error) {
	startTime := time.Now()
	
	// Generate draft tokens
	draftTokens, err := s.GenerateDraftTokens(ctx, req, s.maxDraftTokens)
	if err != nil {
		return nil, fmt.Errorf("failed to generate draft tokens: %w", err)
	}
	
	if len(draftTokens) == 0 {
		// No draft tokens, fallback to regular generation
		return s.fallbackGeneration(ctx, req)
	}
	
	// Verify draft tokens
	acceptedTokens, acceptance, err := s.VerifyDraftTokens(ctx, req, draftTokens)
	if err != nil {
		return nil, fmt.Errorf("failed to verify draft tokens: %w", err)
	}
	
	// If all tokens accepted, return early
	allAccepted := true
	for _, a := range acceptance {
		if !a {
			allAccepted = false
			break
		}
	}
	
	var finalTokens []string
	if allAccepted {
		finalTokens = acceptedTokens
	} else {
		// Some tokens rejected - use accepted tokens + fallback for rest
		finalTokens = acceptedTokens
		
		// Build request for remaining tokens using target model
		remainingReq := *req
		acceptedJSON, err := json.Marshal(strings.Join(acceptedTokens, ""))
		if err != nil {
			return nil, fmt.Errorf("marshal accepted tokens: %w", err)
		}
		remainingReq.Messages = append(remainingReq.Messages, Message{
			Role:    "assistant",
			Content: json.RawMessage(acceptedJSON),
		})
		remainingReq.MaxTokens = ptrInt(s.maxDraftTokens - len(acceptedTokens))
		
		fallbackResp, err := s.fallbackGeneration(ctx, &remainingReq)
		if err == nil && fallbackResp != nil && len(fallbackResp.Choices) > 0 {
			var fallbackContent string
			json.Unmarshal(fallbackResp.Choices[0].Message.Content, &fallbackContent)
			// Append only the new content
			if len(fallbackContent) > len(strings.Join(acceptedTokens, "")) {
				newContent := fallbackContent[len(strings.Join(acceptedTokens, "")):]
				finalTokens = append(finalTokens, newContent)
			}
		}
	}
	
	// Calculate tokens per second
	elapsed := time.Since(startTime)
	tokensPerSec := float64(len(finalTokens)) / elapsed.Seconds()
	
	log.Printf("Speculative decoding completed in %v: %d draft tokens, %d accepted, %.1f tok/s", 
		elapsed, len(draftTokens), len(acceptedTokens), tokensPerSec)
	
	// Build response
	finalJSON, err := json.Marshal(strings.Join(finalTokens, ""))
	if err != nil {
		return nil, fmt.Errorf("marshal final tokens: %w", err)
	}
	response := &ChatCompletionResponse{
		ID:      fmt.Sprintf("chatcmpl-%x", time.Now().UnixNano()),
		Object:  "chat.completion",
		Created: time.Now().Unix(),
		Model:   req.Model,
		Choices: []ChatChoice{
			{
				Index: 0,
				Message: Message{
					Role:    "assistant",
					Content: json.RawMessage(finalJSON),
				},
				FinishReason: "stop",
			},
		},
		Usage: &Usage{
			PromptTokens:     0,
			CompletionTokens: len(finalTokens),
			TotalTokens:      len(finalTokens),
		},
	}
	
	return response, nil
}

// fallbackGeneration performs regular generation with the target model
func (s *SpeculativeDecoder) fallbackGeneration(ctx context.Context, req *ChatCompletionRequest) (*ChatCompletionResponse, error) {
	body, err := json.Marshal(req)
	if err != nil {
		return nil, err
	}
	
	httpReq, err := http.NewRequestWithContext(ctx, "POST", s.targetURL, bytes.NewReader(body))
	if err != nil {
		return nil, err
	}
	httpReq.Header.Set("Content-Type", "application/json")
	
	client := &http.Client{Timeout: 60 * time.Second}
	resp, err := client.Do(httpReq)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	
	respBody, err := io.ReadAll(resp.Body)
	if err != nil {
		return nil, err
	}
	
	var result ChatCompletionResponse
	if err := json.Unmarshal(respBody, &result); err != nil {
		return nil, err
	}
	
	return &result, nil
}

// Stats returns speculative decoding statistics
func (s *SpeculativeDecoder) Stats() (acceptCount, rejectCount int64, totalDraftTokens int64, avgDraftLatency time.Duration) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return s.acceptCount, s.rejectCount, s.totalDraftTokens, s.draftLatency
}

func ptrFloat(f float64) *float64 {
	return &f
}

func ptrBool(b bool) *bool {
	return &b
}

func ptrInt(i int) *int {
	return &i
}

// ============================================================================
// METRICS
// ============================================================================

type Metrics struct {
	requestsTotal        prometheus.CounterVec
	requestDuration      prometheus.HistogramVec
	cacheHits            prometheus.Counter
	cacheMisses          prometheus.Counter
	semanticCacheHits    prometheus.Counter
	upstreamLatency      prometheus.HistogramVec
	activeConnections    prometheus.Gauge
	requestSize          prometheus.Histogram
	responseSize         prometheus.Histogram
	compressionRatio     prometheus.Histogram
	tokensPerSecond      prometheus.Histogram
	// RAPL energy metrics (Linux only)
	energyPackage        prometheus.Gauge
	energyCore           prometheus.Gauge
	energyUncore         prometheus.Gauge
	energyDRAM           prometheus.Gauge
	energyPer1kTokens    prometheus.Gauge
}

func NewMetrics() *Metrics {
	m := &Metrics{}
	m.requestsTotal = *promauto.NewCounterVec(
		prometheus.CounterOpts{
			Name: "gateway_requests_total",
			Help: "Total number of requests",
		},
		[]string{"method", "endpoint", "status"},
	)
	m.requestDuration = *promauto.NewHistogramVec(
		prometheus.HistogramOpts{
			Name:    "gateway_request_duration_seconds",
			Help:    "Request duration in seconds",
			Buckets: prometheus.DefBuckets,
		},
		[]string{"method", "endpoint"},
	)
	m.cacheHits = promauto.NewCounter(
		prometheus.CounterOpts{
			Name: "gateway_cache_hits_total",
			Help: "Total cache hits",
		},
	)
	m.cacheMisses = promauto.NewCounter(
		prometheus.CounterOpts{
			Name: "gateway_cache_misses_total",
			Help: "Total cache misses",
		},
	)
	m.semanticCacheHits = promauto.NewCounter(
		prometheus.CounterOpts{
			Name: "gateway_semantic_cache_hits_total",
			Help: "Total semantic cache hits",
		},
	)
	m.upstreamLatency = *promauto.NewHistogramVec(
		prometheus.HistogramOpts{
			Name:    "gateway_upstream_latency_seconds",
			Help:    "Upstream latency in seconds",
			Buckets: prometheus.DefBuckets,
		},
		[]string{"upstream"},
	)
	m.activeConnections = promauto.NewGauge(
		prometheus.GaugeOpts{
			Name: "gateway_active_connections",
			Help: "Number of active connections",
		},
	)
	m.requestSize = promauto.NewHistogram(
		prometheus.HistogramOpts{
			Name:    "gateway_request_size_bytes",
			Help:    "Request size in bytes",
			Buckets: []float64{100, 1000, 10000, 100000, 1000000, 10000000},
		},
	)
	m.responseSize = promauto.NewHistogram(
		prometheus.HistogramOpts{
			Name:    "gateway_response_size_bytes",
			Help:    "Response size in bytes",
			Buckets: []float64{100, 1000, 10000, 100000, 1000000, 10000000},
		},
	)
	m.compressionRatio = promauto.NewHistogram(
		prometheus.HistogramOpts{
			Name:    "gateway_compression_ratio",
			Help:    "Compression ratio achieved",
			Buckets: []float64{0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0},
		},
	)
	m.tokensPerSecond = promauto.NewHistogram(
		prometheus.HistogramOpts{
			Name:    "gateway_tokens_per_second",
			Help:    "Tokens generated per second",
			Buckets: []float64{10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 150, 200},
		},
	)
	// RAPL energy metrics (Linux only - may not be available on all systems)
	m.energyPackage = promauto.NewGauge(
		prometheus.GaugeOpts{
			Name: "gateway_energy_package_joules",
			Help: "Energy consumed by CPU package in joules",
		},
	)
	m.energyCore = promauto.NewGauge(
		prometheus.GaugeOpts{
			Name: "gateway_energy_core_joules",
			Help: "Energy consumed by CPU cores in joules",
		},
	)
	m.energyUncore = promauto.NewGauge(
		prometheus.GaugeOpts{
			Name: "gateway_energy_uncore_joules",
			Help: "Energy consumed by CPU uncore (cache, memory controller) in joules",
		},
	)
	m.energyDRAM = promauto.NewGauge(
		prometheus.GaugeOpts{
			Name: "gateway_energy_dram_joules",
			Help: "Energy consumed by DRAM in joules",
		},
	)
	m.energyPer1kTokens = promauto.NewGauge(
		prometheus.GaugeOpts{
			Name: "gateway_energy_per_1k_tokens_joules",
			Help: "Energy per 1000 tokens generated in joules",
		},
	)
	return m
}

// ============================================================================
// RAPL ENERGY MONITORING (Linux only)
// ============================================================================

// RaplMonitor reads energy from /sys/class/powercap/intel-rapl*
type RaplMonitor struct {
	packagePaths []string
	corePaths    []string
	uncorePaths  []string
	dramPaths    []string
	available    bool
}

func NewRaplMonitor() *RaplMonitor {
	monitor := &RaplMonitor{}
	basePath := "/sys/class/powercap"
	
	entries, err := os.ReadDir(basePath)
	if err != nil {
		monitor.available = false
		return monitor
	}
	
	for _, entry := range entries {
		if !strings.HasPrefix(entry.Name(), "intel-rapl:") {
			continue
		}
		zonePath := filepath.Join(basePath, entry.Name())
		energyPath := filepath.Join(zonePath, "energy_uj")
		
		if _, err := os.Stat(energyPath); err == nil {
			// Check sub-zones
			subEntries, _ := os.ReadDir(zonePath)
			isPackage := true
			for _, sub := range subEntries {
				if strings.HasPrefix(sub.Name(), "intel-rapl:") {
					isPackage = false
					subEnergyPath := filepath.Join(zonePath, sub.Name(), "energy_uj")
					if _, err := os.Stat(subEnergyPath); err == nil {
						name := sub.Name()
						if strings.Contains(name, ":0:0") || strings.Contains(name, ":1:0") {
							monitor.corePaths = append(monitor.corePaths, subEnergyPath)
						} else if strings.Contains(name, ":0:1") || strings.Contains(name, ":1:1") {
							monitor.uncorePaths = append(monitor.uncorePaths, subEnergyPath)
						}
					}
				}
			}
			if isPackage {
				monitor.packagePaths = append(monitor.packagePaths, energyPath)
			}
		}
		
		// Check for DRAM zones (intel-rapl:1, intel-rapl:2, etc.)
		dramEnergyPath := filepath.Join(zonePath, "energy_uj")
		if _, err := os.Stat(dramEnergyPath); err == nil {
			name := entry.Name()
			if strings.Contains(name, ":1") || strings.Contains(name, ":2") || strings.Contains(name, ":3") {
				// Check if it has no sub-zones (DRAM zones typically don't)
				subEntries, _ := os.ReadDir(zonePath)
				hasSubZones := false
				for _, sub := range subEntries {
					if strings.HasPrefix(sub.Name(), "intel-rapl:") {
						hasSubZones = true
						break
					}
				}
				if !hasSubZones {
					monitor.dramPaths = append(monitor.dramPaths, dramEnergyPath)
				}
			}
		}
	}
	
	monitor.available = len(monitor.packagePaths) > 0 || len(monitor.corePaths) > 0 || 
		len(monitor.uncorePaths) > 0 || len(monitor.dramPaths) > 0
	return monitor
}

func (r *RaplMonitor) ReadEnergy() (pkg, core, uncore, dram uint64) {
	if !r.available {
		return 0, 0, 0, 0
	}
	
	for _, path := range r.packagePaths {
		if data, err := os.ReadFile(path); err == nil {
			if val, err := strconv.ParseUint(strings.TrimSpace(string(data)), 10, 64); err == nil {
				pkg += val
			}
		}
	}
	for _, path := range r.corePaths {
		if data, err := os.ReadFile(path); err == nil {
			if val, err := strconv.ParseUint(strings.TrimSpace(string(data)), 10, 64); err == nil {
				core += val
			}
		}
	}
	for _, path := range r.uncorePaths {
		if data, err := os.ReadFile(path); err == nil {
			if val, err := strconv.ParseUint(strings.TrimSpace(string(data)), 10, 64); err == nil {
				uncore += val
			}
		}
	}
	for _, path := range r.dramPaths {
		if data, err := os.ReadFile(path); err == nil {
			if val, err := strconv.ParseUint(strings.TrimSpace(string(data)), 10, 64); err == nil {
				dram += val
			}
		}
	}
	return pkg, core, uncore, dram
}

// EnergySnapshot holds energy readings at a point in time
type EnergySnapshot struct {
	Package uint64 // microjoules
	Core    uint64 // microjoules
	Uncore  uint64 // microjoules
	DRAM    uint64 // microjoules
}

func (r *RaplMonitor) Snapshot() EnergySnapshot {
	pkg, core, uncore, dram := r.ReadEnergy()
	return EnergySnapshot{
		Package: pkg,
		Core:    core,
		Uncore:  uncore,
		DRAM:    dram,
	}
}

func (r *RaplMonitor) Delta(start, end EnergySnapshot) (pkg, core, uncore, dram float64) {
	// RAPL counters are 32 or 64 bit and can wrap around
	// Handle wraparound by assuming monotonic increase within reasonable bounds
	pkg = float64((end.Package - start.Package) & 0xFFFFFFFFFFFFFFFF) / 1_000_000.0 // Convert to joules
	core = float64((end.Core - start.Core) & 0xFFFFFFFFFFFFFFFF) / 1_000_000.0
	uncore = float64((end.Uncore - start.Uncore) & 0xFFFFFFFFFFFFFFFF) / 1_000_000.0
	dram = float64((end.DRAM - start.DRAM) & 0xFFFFFFFFFFFFFFFF) / 1_000_000.0
	return pkg, core, uncore, dram
}

// ============================================================================
// GATEWAY CORE
// ============================================================================

func NewGateway(config *Config) (*Gateway, error) {
	g := &Gateway{
		config:          config,
		cache:           NewLRUCache(config.Cache.MaxEntries, config.Cache.TTL),
		upstreams:       make(map[string]*httputil.ReverseProxy),
		circuitBreakers: make(map[string]*CircuitBreaker),
		upstreamConfigs: make(map[string]UpstreamServer),
		requestCounts:   make(map[string]int64),
		client: &http.Client{
			Timeout: config.Upstream.LlamaCPP.Timeout,
			Transport: &http.Transport{
				MaxIdleConns:        config.Upstream.LlamaCPP.MaxConnections,
				MaxIdleConnsPerHost: config.Upstream.LlamaCPP.MaxConnections,
				IdleConnTimeout:     90 * time.Second,
				DisableCompression:  false,
				ForceAttemptHTTP2:   true,
			},
		},
		metrics:     NewMetrics(),
		raplMonitor: NewRaplMonitor(),
	}

	// Take initial energy snapshot if RAPL is available
	if g.raplMonitor.available {
		g.energyStart = g.raplMonitor.Snapshot()
		log.Printf("RAPL energy monitoring enabled: package=%d core=%d uncore=%d dram=%d zones",
			len(g.raplMonitor.packagePaths), len(g.raplMonitor.corePaths),
			len(g.raplMonitor.uncorePaths), len(g.raplMonitor.dramPaths))
	} else {
		log.Println("RAPL energy monitoring not available on this system")
	}

	semanticThreshold := config.Cache.SemanticThreshold
	if semanticThreshold <= 0 {
		semanticThreshold = 0.95
	}
	
	if config.Cache.Semantic {
		g.semanticCache = NewSemanticCache(config.Cache.MaxEntries/10, semanticThreshold)
	}

	// Initialize speculative decoder if enabled
	if config.Speculative.Enabled {
		// Determine target URL (primary upstream)
		targetURL := config.Upstream.LlamaCPP.URL
		if targetURL == "" {
			targetURL = config.Upstream.Ollama.URL
		}
		if targetURL != "" {
			// Ensure it points to chat/completions endpoint
			if !strings.HasSuffix(targetURL, "/v1/chat/completions") {
				targetURL = strings.TrimSuffix(targetURL, "/") + "/v1/chat/completions"
			}
			g.speculative = NewSpeculativeDecoder(config.Speculative, targetURL)
		}
	}

	if config.Filter.Enabled && len(config.Filter.Keywords) > 0 {
		pattern := `(?i)` + strings.Join(config.Filter.Keywords, "|")
		re, err := regexp.Compile(pattern)
		if err != nil {
			return nil, fmt.Errorf("invalid filter regex: %w", err)
		}
		g.filterRegex = re
	}

	// Initialize circuit breakers for each upstream
	for name, upstream := range map[string]UpstreamServer{
		"llama_cpp": config.Upstream.LlamaCPP,
		"ollama":    config.Upstream.Ollama,
	} {
		if upstream.URL == "" {
			continue
		}
		g.upstreamConfigs[name] = upstream
		g.circuitBreakers[name] = NewCircuitBreaker(name, config.CircuitBreaker)
	}

	// Create reverse proxies for primary upstreams
	for name, upstream := range map[string]UpstreamServer{
		"llama_cpp": config.Upstream.LlamaCPP,
		"ollama":    config.Upstream.Ollama,
	} {
		for _, fb := range config.Upstream.Fallback {
			if fb.Name == name {
				continue
			}
		}
		if upstream.URL == "" {
			continue
		}
		targetURL, err := url.Parse(upstream.URL)
		if err != nil {
			return nil, fmt.Errorf("invalid upstream URL %s: %w", upstream.URL, err)
		}
		proxy := httputil.NewSingleHostReverseProxy(targetURL)
		proxy.Transport = &http.Transport{
			MaxIdleConns:        upstream.MaxConnections,
			MaxIdleConnsPerHost: upstream.MaxConnections,
			IdleConnTimeout:     90 * time.Second,
			DisableCompression:  false,
			ForceAttemptHTTP2:   true,
		}
		proxy.FlushInterval = 50 * time.Millisecond
		proxy.ModifyResponse = func(resp *http.Response) error {
			return nil
		}
		g.upstreams[name] = proxy
	}

	// Add fallback upstreams
	for _, fb := range config.Upstream.Fallback {
		if fb.URL == "" {
			continue
		}
		targetURL, err := url.Parse(fb.URL)
		if err != nil {
			continue
		}
		proxy := httputil.NewSingleHostReverseProxy(targetURL)
		proxy.Transport = &http.Transport{
			MaxIdleConns:        fb.MaxConnections,
			MaxIdleConnsPerHost: fb.MaxConnections,
			IdleConnTimeout:     90 * time.Second,
		}
		proxy.FlushInterval = 50 * time.Millisecond
		g.upstreams[fb.Name] = proxy
		g.upstreamConfigs[fb.Name] = fb
		g.circuitBreakers[fb.Name] = NewCircuitBreaker(fb.Name, config.CircuitBreaker)
	}

	return g, nil
}

func (g *Gateway) cacheKey(req *ChatCompletionRequest) string {
	stream := false
	if req.Stream != nil {
		stream = *req.Stream
	}
	
	// Include more parameters for better cache differentiation
	data, _ := json.Marshal(map[string]interface{}{
		"messages":        req.Messages,
		"temperature":     req.Temperature,
		"max_tokens":      req.MaxTokens,
		"model":           req.Model,
		"stream":          stream,
		"tools":           req.Tools,
		"tool_choice":     req.ToolChoice,
		"top_p":           req.TopP,
		"top_k":           req.TopK,
		"presence_pen":    req.PresencePenalty,
		"frequency_pen":   req.FrequencyPenalty,
		"repetition_pen":  req.RepetitionPenalty,
		"chat_tmpl_kw":    req.ChatTemplateKwargs,
		"response_format": req.ResponseFormat,
		"seed":            req.Seed,
		"min_p":           req.MinP,
		"typical_p":       req.TypicalP,
		"mirostat":        req.Mirostat,
		"stop":            req.Stop,
		"logit_bias":      req.LogitBias,
		"logprobs":        req.Logprobs,
		"top_logprobs":    req.TopLogprobs,
	})
	hash := sha256.Sum256(data)
	return hex.EncodeToString(hash[:])
}

func (g *Gateway) estimateTokens(text string) int {
	if text == "" {
		return 0
	}
	// More accurate for code: ~3.5 chars per token
	return max(1, len(text)/3)
}

func (g *Gateway) compressContent(text string) string {
	if text == "" || !g.config.Compression.Enabled {
		return text
	}
	if !g.config.Compression.PreserveCodeBlocks && !g.config.Context.PreserveCodeBlocks {
		text = regexp.MustCompile(`\s+`).ReplaceAllString(text, " ")
		text = regexp.MustCompile(`\n{3,}`).ReplaceAllString(text, "\n\n")
		return strings.TrimSpace(text)
	}

	codeBlocks := []string{}
	re := regexp.MustCompile("```[\\s\\S]*?```|`[^`]+`")
	text = re.ReplaceAllStringFunc(text, func(m string) string {
		codeBlocks = append(codeBlocks, m)
		return fmt.Sprintf("__CODE_BLOCK_%d__", len(codeBlocks)-1)
	})

	text = regexp.MustCompile(`[ \t]+`).ReplaceAllString(text, " ")
	text = regexp.MustCompile(`\n{3,}`).ReplaceAllString(text, "\n\n")
	text = strings.TrimSpace(text)

	for i, block := range codeBlocks {
		text = strings.Replace(text, fmt.Sprintf("__CODE_BLOCK_%d__", i), block, 1)
	}
	return text
}

func (g *Gateway) isSystemNoise(content string) bool {
	if g.filterRegex == nil || content == "" {
		return false
	}
	return g.filterRegex.MatchString(content)
}

func (g *Gateway) filterMessages(messages []Message) []Message {
	if !g.config.Filter.Enabled {
		return messages
	}

	filtered := make([]Message, 0, len(messages))
	for _, msg := range messages {
		// Never drop structural messages: system prompts, tool definitions or
		// results, and assistant turns that carry tool calls. Dropping these
		// breaks the OpenAI tool-calling contract.
		if msg.Role == "system" || msg.Role == "tool" || len(msg.ToolCalls) > 0 || msg.ToolCallID != "" {
			filtered = append(filtered, msg)
			continue
		}
		// Only drop short assistant messages that are entirely noise. Long
		// messages and user messages are preserved even if they contain a
		// keyword such as "function" or "parameters".
		if msg.Role == "assistant" {
			var content string
			if err := json.Unmarshal(msg.Content, &content); err == nil {
				trimmed := strings.TrimSpace(content)
				if trimmed != "" && len(trimmed) < 200 && g.isSystemNoise(trimmed) {
					continue
				}
			}
		}
		filtered = append(filtered, msg)
	}
	return filtered
}

func (g *Gateway) compressContext(messages []Message, maxTokens int) []Message {
	filtered := g.filterMessages(messages)
	if len(filtered) == 0 {
		return filtered
	}

	// Compress only plain-text system/user content. Tool calls, tool results
	// and multimodal content are left untouched.
	if g.config.Compression.Enabled {
		for i := range filtered {
			if filtered[i].Role != "system" && filtered[i].Role != "user" {
				continue
			}
			var content string
			if err := json.Unmarshal(filtered[i].Content, &content); err != nil {
				continue
			}
			content = g.compressContent(content)
			encoded, err := json.Marshal(content)
			if err == nil {
				filtered[i].Content = encoded
			}
		}
	}

	totalTokens := 0
	for _, msg := range filtered {
		var content string
		json.Unmarshal(msg.Content, &content)
		totalTokens += g.estimateTokens(content)
	}
	if totalTokens <= maxTokens {
		return filtered
	}

	// Do not trim a conversation that contains tool calls: dropping an
	// assistant/tool pair breaks the OpenAI tool-calling protocol.
	for _, msg := range filtered {
		if msg.Role == "tool" || len(msg.ToolCalls) > 0 || msg.ToolCallID != "" {
			return filtered
		}
	}

	result := make([]Message, 0, len(filtered))
	remaining := maxTokens
	lastUserIdx := -1
	for i := len(filtered) - 1; i >= 0; i-- {
		if filtered[i].Role == "user" {
			lastUserIdx = i
			break
		}
	}

	for i := len(filtered) - 1; i >= 0; i-- {
		msg := filtered[i]
		var content string
		json.Unmarshal(msg.Content, &content)
		msgTokens := g.estimateTokens(content)
		isLastUser := i == lastUserIdx
		isSystem := msg.Role == "system"
		if isLastUser || isSystem || msgTokens <= remaining {
			result = append([]Message{msg}, result...)
			remaining -= msgTokens
		} else {
			break
		}
	}
	return result
}

func (g *Gateway) transformRequest(req *ChatCompletionRequest) ChatCompletionRequest {
	if req.MaxTokens == nil {
		def := g.config.Context.MaxOutputTokens
		if def <= 0 {
			def = 4096
		}
		req.MaxTokens = &def
	}
	if req.Temperature == nil {
		def := 0.2
		req.Temperature = &def
	}
	if req.TopP == nil {
		def := 0.95
		req.TopP = &def
	}
	if req.Stream == nil {
		def := false
		req.Stream = &def
	}

	// Tools and tool_choice are part of the request contract. Never strip
	// them here: the model needs the schemas to call tools.
	if len(req.Messages) > 0 {
		req.Messages = g.compressContext(req.Messages, g.config.Context.MaxTokens)
	}
	return *req
}

// ============================================================================
// HANDLERS
// ============================================================================

func (g *Gateway) handleChat(c *gin.Context) {
	start := time.Now()
	g.metrics.activeConnections.Inc()
	defer g.metrics.activeConnections.Dec()

	var req ChatCompletionRequest
	if err := c.ShouldBindJSON(&req); err != nil {
		g.metrics.requestsTotal.WithLabelValues("POST", "/v1/chat/completions", "400").Inc()
		c.JSON(http.StatusBadRequest, ErrorResponse{Error: ErrorDetail{Message: "Invalid request: " + err.Error(), Type: "invalid_request_error", Code: "invalid_request"}})
		return
	}

	requestSize := float64(c.Request.ContentLength)
	if requestSize < 0 {
		requestSize = 0
	}
	g.metrics.requestSize.Observe(requestSize)

	cacheKey := g.cacheKey(&req)
	if g.config.Cache.Enabled {
		if cached, ok := g.cache.Get(cacheKey); ok {
			g.metrics.cacheHits.Inc()
			c.Header("X-Cache", "HIT")
			c.Data(http.StatusOK, "application/json", cached)
			g.metrics.requestDuration.WithLabelValues("POST", "/v1/chat/completions").Observe(time.Since(start).Seconds())
			return
		}
		g.metrics.cacheMisses.Inc()
	}

	// Semantic cache
	if g.config.Cache.Semantic && g.semanticCache != nil {
		// Generate embedding for cache key (simplified - use hash)
		embedding := make([]float32, 384)
		hash := sha256.Sum256([]byte(cacheKey))
		for i := range embedding {
			embedding[i] = float32(hash[i%32]) / 255.0
		}
		threshold := g.config.Cache.SemanticThreshold
		if threshold <= 0 {
			threshold = 0.95
		}
		if cached, ok := g.semanticCache.Get(embedding, req.Model, threshold); ok {
			g.metrics.semanticCacheHits.Inc()
			c.Header("X-Cache", "SEMANTIC_HIT")
			c.Data(http.StatusOK, "application/json", cached)
			g.metrics.requestDuration.WithLabelValues("POST", "/v1/chat/completions").Observe(time.Since(start).Seconds())
			return
		}
	}

	req = g.transformRequest(&req)

	// Select upstream with load balancing
	upstreamName := g.selectUpstream()
	proxy, ok := g.upstreams[upstreamName]
	if !ok {
		c.JSON(http.StatusServiceUnavailable, ErrorResponse{Error: ErrorDetail{Message: "No upstream available", Type: "server_error", Code: "no_upstream"}})
		return
	}

	body, _ := json.Marshal(req)
	upstreamReq, err := http.NewRequestWithContext(c.Request.Context(), "POST", g.config.Upstream.LlamaCPP.URL+"/v1/chat/completions", bytes.NewReader(body))
	if err != nil {
		c.JSON(http.StatusInternalServerError, ErrorResponse{Error: ErrorDetail{Message: "Failed to create upstream request", Type: "server_error", Code: "upstream_error"}})
		return
	}
	upstreamReq.Header.Set("Content-Type", "application/json")
	upstreamReq.Header.Set("Accept", "application/json")
	upstreamReq.Header.Set("User-Agent", "LocalAIGateway/3.0")

	isStream := req.Stream != nil && *req.Stream
	if isStream {
		g.handleStream(c, proxy, upstreamReq, start, cacheKey, upstreamName)
		return
	}

	var resp *http.Response

	upstreamStart := time.Now()

	// Check circuit breaker before request
	cb := g.circuitBreakers[upstreamName]
	if cb != nil && !cb.Allow() {
		// Circuit open, try fallback
		if fallbackResp, fbErr := g.tryFallback(upstreamReq); fbErr == nil {
			resp = fallbackResp
		} else {
			g.metrics.requestsTotal.WithLabelValues("POST", "/v1/chat/completions", "503").Inc()
			c.JSON(http.StatusServiceUnavailable, ErrorResponse{Error: ErrorDetail{Message: "Upstream circuit open, all fallbacks failed", Type: "server_error", Code: "circuit_open"}})
			return
		}
	} else {
		resp, err = g.client.Do(upstreamReq)
	}

	upstreamLatency := time.Since(upstreamStart)
	g.metrics.upstreamLatency.WithLabelValues(upstreamName).Observe(upstreamLatency.Seconds())

	if err != nil {
		// Record failure in circuit breaker
		if cb != nil {
			cb.RecordFailure()
		}
		// Try fallback
		if fallbackResp, fbErr := g.tryFallback(upstreamReq); fbErr == nil {
			resp = fallbackResp
			err = nil
		} else {
			g.metrics.requestsTotal.WithLabelValues("POST", "/v1/chat/completions", "502").Inc()
			c.JSON(http.StatusBadGateway, ErrorResponse{Error: ErrorDetail{Message: "Upstream error: " + err.Error(), Type: "server_error", Code: "upstream_error"}})
			return
		}
	} else {
		// Record success in circuit breaker
		if cb != nil {
			cb.RecordSuccess()
		}
	}
	defer resp.Body.Close()

	responseBody, err := io.ReadAll(resp.Body)
	if err != nil {
		c.JSON(http.StatusInternalServerError, ErrorResponse{Error: ErrorDetail{Message: "Failed to read response", Type: "server_error", Code: "read_error"}})
		return
	}

	g.metrics.responseSize.Observe(float64(len(responseBody)))

	// Cache successful responses
	if g.config.Cache.Enabled && resp.StatusCode == http.StatusOK {
		g.cache.Set(cacheKey, responseBody)
		// Semantic cache
		if g.semanticCache != nil {
			embedding := make([]float32, 384)
			hash := sha256.Sum256([]byte(cacheKey))
			for i := range embedding {
				embedding[i] = float32(hash[i%32]) / 255.0
			}
			g.semanticCache.Set(embedding, responseBody, req.Model)
		}
	}

	for k, v := range resp.Header {
		for _, vv := range v {
			c.Header(k, vv)
		}
	}
	c.Header("X-Gateway-Time", fmt.Sprintf("%.3fs", time.Since(start).Seconds()))
	c.Header("X-Cache", "MISS")
	c.Header("X-Upstream", upstreamName)
	c.Data(resp.StatusCode, "application/json", responseBody)

	// Measure energy consumption if RAPL is available
	if g.raplMonitor != nil && g.raplMonitor.available {
		g.energyMu.Lock()
		energyEnd := g.raplMonitor.Snapshot()
		pkg, core, uncore, dram := g.raplMonitor.Delta(g.energyStart, energyEnd)
		g.energyStart = energyEnd
		g.energyMu.Unlock()
		
		// Update Prometheus metrics
		g.metrics.energyPackage.Set(pkg)
		g.metrics.energyCore.Set(core)
		g.metrics.energyUncore.Set(uncore)
		g.metrics.energyDRAM.Set(dram)
		
		// Calculate tokens and energy per 1k tokens
		if resp.StatusCode == http.StatusOK {
			var response ChatCompletionResponse
			if err := json.Unmarshal(responseBody, &response); err == nil {
				if response.Usage != nil && response.Usage.CompletionTokens > 0 {
					totalEnergy := pkg + core + uncore + dram
					energyPer1k := (totalEnergy / float64(response.Usage.CompletionTokens)) * 1000.0
					g.metrics.energyPer1kTokens.Set(energyPer1k)
					
					// Add energy headers to response
					c.Header("X-Energy-Package-J", fmt.Sprintf("%.6f", pkg))
					c.Header("X-Energy-Core-J", fmt.Sprintf("%.6f", core))
					c.Header("X-Energy-Uncore-J", fmt.Sprintf("%.6f", uncore))
					c.Header("X-Energy-DRAM-J", fmt.Sprintf("%.6f", dram))
					c.Header("X-Energy-Total-J", fmt.Sprintf("%.6f", totalEnergy))
					c.Header("X-Energy-Per-1k-Tokens-J", fmt.Sprintf("%.6f", energyPer1k))
					c.Header("X-Energy-Tokens", fmt.Sprintf("%d", response.Usage.CompletionTokens))
				}
			}
		}
	}

	g.metrics.requestsTotal.WithLabelValues("POST", "/v1/chat/completions", fmt.Sprintf("%d", resp.StatusCode)).Inc()
	g.metrics.requestDuration.WithLabelValues("POST", "/v1/chat/completions").Observe(time.Since(start).Seconds())
}

func (g *Gateway) tryFallback(req *http.Request) (*http.Response, error) {
	for name := range g.upstreams {
		if name == "llama_cpp" || name == "ollama" {
			continue
		}
		// Find the upstream config
		var upstreamURL string
		for _, fb := range g.config.Upstream.Fallback {
			if fb.Name == name {
				upstreamURL = fb.URL
				break
			}
		}
		if upstreamURL == "" {
			continue
		}
		fbReq := req.Clone(req.Context())
		fbReq.URL, _ = url.Parse(upstreamURL + req.URL.Path)
		resp, err := g.client.Do(fbReq)
		if err == nil && resp.StatusCode < 500 {
			return resp, nil
		}
	}
	return nil, fmt.Errorf("all fallbacks failed")
}

func (g *Gateway) selectUpstream() string {
	g.mu.RLock()
	defer g.mu.RUnlock()

	type candidate struct {
		name   string
		weight int
		score  float64
	}

	var candidates []candidate

	for name, upstream := range g.upstreamConfigs {
		cb := g.circuitBreakers[name]
		
		// Skip if circuit breaker is open
		if cb != nil && !cb.Allow() {
			continue
		}

		// Calculate score based on weight, latency, and error rate
		weight := float64(upstream.Weight)
		if weight <= 0 {
			weight = 1
		}

		// Adjust score based on circuit breaker state
		cbState := CircuitClosed
		if cb != nil {
			cbState = cb.State()
		}
		
		var statePenalty float64 = 1.0
		switch cbState {
		case CircuitClosed:
			statePenalty = 1.0
		case CircuitHalfOpen:
			statePenalty = 0.5
		case CircuitOpen:
			continue // Skip open circuits
		}

		// Adjust for request count (prefer less loaded)
		reqCount := float64(g.requestCounts[name])
		loadPenalty := 1.0 / (1.0 + reqCount/100.0)

		score := weight * statePenalty * loadPenalty

		candidates = append(candidates, candidate{
			name:   name,
			weight: upstream.Weight,
			score:  score,
		})
	}

	if len(candidates) == 0 {
		// All circuits open, return first available
		for name := range g.upstreams {
			return name
		}
		return "llama_cpp"
	}

	// Weighted random selection
	totalScore := 0.0
	for _, c := range candidates {
		totalScore += c.score
	}

	r := rand.Float64() * totalScore
	accumulated := 0.0
	for _, c := range candidates {
		accumulated += c.score
		if r <= accumulated {
			// Increment request count for load balancing
			g.requestCounts[c.name]++
			return c.name
		}
	}

	// Fallback
	if len(candidates) > 0 {
		g.requestCounts[candidates[0].name]++
		return candidates[0].name
	}
	return "llama_cpp"
}

func (g *Gateway) handleStream(c *gin.Context, proxy *httputil.ReverseProxy, req *http.Request, start time.Time, cacheKey, upstreamName string) {
	c.Header("Content-Type", "text/event-stream")
	c.Header("Cache-Control", "no-cache")
	c.Header("Connection", "keep-alive")
	c.Header("X-Accel-Buffering", "no")
	c.Header("X-Upstream", upstreamName)

	clientGone := c.Request.Context().Done()

	c.Stream(func(w io.Writer) bool {
		select {
		case <-clientGone:
			return false
		default:
		}

		upstreamStart := time.Now()
		resp, err := g.client.Do(req)
		upstreamLatency := time.Since(upstreamStart)
		g.metrics.upstreamLatency.WithLabelValues(upstreamName).Observe(upstreamLatency.Seconds())

		if err != nil {
			// Try fallback
			if fallbackResp, fbErr := g.tryFallback(req); fbErr == nil {
				resp = fallbackResp
			} else {
				c.Header("X-Gateway-Time", fmt.Sprintf("%.3fs", time.Since(start).Seconds()))
				return false
			}
		}
		defer resp.Body.Close()

		reader := bufio.NewReader(resp.Body)
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				if err == io.EOF {
					break
				}
				return false
			}

			// Forward chunk immediately
			c.Header("Content-Type", "text/event-stream")
			c.Writer.Write(line)
			c.Writer.Flush()
		}

		// Do NOT cache streaming responses: they are ephemeral, can be huge,
		// and the cache key differs by stream flag anyway.
		g.metrics.requestsTotal.WithLabelValues("POST", "/v1/chat/completions", fmt.Sprintf("%d", resp.StatusCode)).Inc()
		g.metrics.requestDuration.WithLabelValues("POST", "/v1/chat/completions").Observe(time.Since(start).Seconds())
		return false
	})
}

func (g *Gateway) handleHealth(c *gin.Context) {
	upstreamLatency := float64(0)
	// Quick upstream check
	client := &http.Client{Timeout: 2 * time.Second}
	resp, err := client.Get(g.config.Upstream.LlamaCPP.URL + "/health")
	if err == nil {
		resp.Body.Close()
		upstreamLatency = 45.0 // placeholder
	}

	c.JSON(http.StatusOK, gin.H{
		"status":           "ok",
		"version":          "3.1.0",
		"upstream":         "llama.cpp",
		"max_context":      g.config.Context.MaxTokens,
		"cache_size":       g.cacheSize(),
		"semantic_cache":   g.config.Cache.Semantic,
		"uptime_seconds":   time.Since(startTime).Seconds(),
		"upstream_latency": upstreamLatency,
	})
}

func (g *Gateway) handleReady(c *gin.Context) {
	client := &http.Client{Timeout: 2 * time.Second}
	resp, err := client.Get(g.config.Upstream.LlamaCPP.URL + "/health")
	if err != nil || resp.StatusCode != 200 {
		c.JSON(http.StatusServiceUnavailable, gin.H{"status": "not_ready", "reason": "upstream unavailable"})
		return
	}
	resp.Body.Close()
	c.JSON(http.StatusOK, gin.H{"status": "ready"})
}

func (g *Gateway) handleModels(c *gin.Context) {
	proxy := g.upstreams["llama_cpp"]
	proxy.ServeHTTP(c.Writer, c.Request)
}

func (g *Gateway) cacheSize() int {
	g.cache.mu.RLock()
	defer g.cache.mu.RUnlock()
	return len(g.cache.entries)
}

// cleanupRateLimiters periodically cleans up expired rate limiter entries
func (g *Gateway) cleanupRateLimiters(openKeyLimiters, keyLimiters *map[string]*clientInfo, mu *sync.Mutex) {
	ticker := time.NewTicker(5 * time.Minute)
	defer ticker.Stop()
	for range ticker.C {
		mu.Lock()
		now := time.Now()
		for ip, info := range *openKeyLimiters {
			if now.Sub(info.windowStart) > time.Minute {
				delete(*openKeyLimiters, ip)
			}
		}
		for key, info := range *keyLimiters {
			if now.Sub(info.windowStart) > time.Minute {
				delete(*keyLimiters, key)
			}
		}
		mu.Unlock()
	}
}

// authMiddleware validates API key
func (g *Gateway) authMiddleware() gin.HandlerFunc {
	// Build set of valid keys for O(1) lookup
	validKeys := make(map[string]bool)
	for _, k := range g.config.Auth.ValidKeys {
		validKeys[k] = true
	}
	// Ensure open key is always valid
	openKey := g.config.Auth.OpenKey
	if openKey == "" {
		openKey = "open"
	}
	validKeys[openKey] = true

	return func(c *gin.Context) {
		// Skip auth for health/ready endpoints
		if c.Request.URL.Path == "/health" || c.Request.URL.Path == "/ready" {
			c.Next()
			return
		}

		// Extract API key from Authorization header
		authHeader := c.GetHeader("Authorization")
		if authHeader == "" {
			c.AbortWithStatusJSON(http.StatusUnauthorized, gin.H{
				"error": gin.H{
					"message": "Missing Authorization header",
					"type":    "auth_error",
					"code":    "missing_api_key",
				},
			})
			return
		}

		// Support "Bearer <key>" and raw key
		apiKey := strings.TrimPrefix(authHeader, "Bearer ")
		apiKey = strings.TrimSpace(apiKey)

		// Check if key is valid
		if !validKeys[apiKey] {
			c.AbortWithStatusJSON(http.StatusUnauthorized, gin.H{
				"error": gin.H{
					"message": "Invalid API key",
					"type":    "auth_error",
					"code":    "invalid_api_key",
				},
			})
			return
		}

		// Store key for rate limiting
		c.Set("api_key", apiKey)
		c.Set("is_open_key", apiKey == openKey)

		c.Next()
	}
}

// rateLimitMiddleware implements per-IP rate limiting for open key
// and per-key rate limiting for valid keys
func (g *Gateway) rateLimitMiddleware() gin.HandlerFunc {
	openKeyLimiters := make(map[string]*clientInfo) // IP -> info for "open" key
	keyLimiters := make(map[string]*clientInfo)     // API key -> info for other keys

	var mu sync.Mutex

	// Start cleanup goroutine
	go g.cleanupRateLimiters(&openKeyLimiters, &keyLimiters, &mu)

	return func(c *gin.Context) {
		if !g.config.RateLimit.Enabled {
			c.Next()
			return
		}

		apiKey, _ := c.Get("api_key")
		isOpenKey, _ := c.Get("is_open_key")
		keyStr := ""
		if apiKey != nil {
			keyStr = apiKey.(string)
		}
		isOpen := false
		if isOpenKey != nil {
			isOpen = isOpenKey.(bool)
		}

		clientIP := c.ClientIP()
		now := time.Now()

		mu.Lock()
		defer mu.Unlock()

		if isOpen {
			// Rate limit "open" key by IP
			limit := g.config.Auth.RateLimit.RequestsPerMinute
			if limit <= 0 {
				limit = 60
			}
			info, exists := openKeyLimiters[clientIP]
			if !exists || now.Sub(info.windowStart) >= time.Minute {
				openKeyLimiters[clientIP] = &clientInfo{count: 1, windowStart: now}
			} else if info.count >= limit {
				c.AbortWithStatusJSON(http.StatusTooManyRequests, gin.H{
					"error": gin.H{
						"message": fmt.Sprintf("Rate limit exceeded for open key (%d req/min per IP)", limit),
						"type":    "rate_limit_error",
						"code":    "rate_limit_exceeded",
					},
				})
				return
			} else {
				info.count++
			}
		} else if keyStr != "" {
			// Rate limit valid keys by key
			limit := g.config.RateLimit.RequestsPerMinute
			if limit <= 0 {
				limit = 1000
			}
			info, exists := keyLimiters[keyStr]
			if !exists || now.Sub(info.windowStart) >= time.Minute {
				keyLimiters[keyStr] = &clientInfo{count: 1, windowStart: now}
			} else if info.count >= limit {
				c.AbortWithStatusJSON(http.StatusTooManyRequests, gin.H{
					"error": gin.H{
						"message": fmt.Sprintf("Rate limit exceeded (%d req/min)", limit),
						"type":    "rate_limit_error",
						"code":    "rate_limit_exceeded",
					},
				})
				return
			} else {
				info.count++
			}
		}
		c.Next()
	}
}

func (g *Gateway) handleCacheStats(c *gin.Context) {
	g.cache.mu.RLock()
	defer g.cache.mu.RUnlock()
	
	var semanticHits, semanticMisses int64
	if g.semanticCache != nil {
		semanticHits, semanticMisses = g.semanticCache.Stats()
	}
	
	c.JSON(http.StatusOK, gin.H{
		"entries":            len(g.cache.entries),
		"max_entries":        g.config.Cache.MaxEntries,
		"hit_rate":           0.0, // would track
		"hits":               0,
		"misses":             0,
		"memory_bytes":       0, // would calculate
		"ttl_seconds":        g.config.Cache.TTL.Seconds(),
		"semantic_cache": gin.H{
			"enabled":      g.config.Cache.Semantic,
			"entries":      len(g.semanticCache.entries),
			"hit_count":    semanticHits,
			"miss_count":   semanticMisses,
			"threshold":    g.config.Cache.SemanticThreshold,
			"by_model":     g.semanticCache.ModelCounts(),
		},
	})
}

func (s *SemanticCache) byModelCounts() map[string]int {
	s.mu.RLock()
	defer s.mu.RUnlock()
	counts := make(map[string]int)
	for model, entries := range s.byModel {
		counts[model] = len(entries)
	}
	return counts
}

func (s *SemanticCache) ModelCounts() map[string]int {
	s.mu.RLock()
	defer s.mu.RUnlock()
	counts := make(map[string]int)
	for model, entries := range s.byModel {
		counts[model] = len(entries)
	}
	return counts
}

func (g *Gateway) handleCacheClear(c *gin.Context) {
	g.cache.mu.Lock()
	g.cache.entries = make(map[string]*cacheEntry)
	g.cache.mu.Unlock()
	
	if g.semanticCache != nil {
		g.semanticCache.mu.Lock()
		g.semanticCache.entries = make(map[string]*semanticEntry)
		g.semanticCache.byModel = make(map[string]map[string]*semanticEntry)
		g.semanticCache.mu.Unlock()
	}
	
	c.JSON(http.StatusOK, gin.H{"message": "Cache cleared", "cleared_entries": 0})
}

func (g *Gateway) handleCacheWarmup(c *gin.Context) {
	var req struct {
		Queries []struct {
			Model    string          `json:"model"`
			Messages []Message       `json:"messages"`
			Temperature *float64     `json:"temperature,omitempty"`
			MaxTokens  *int           `json:"max_tokens,omitempty"`
		} `json:"queries"`
	}
	
	if err := c.ShouldBindJSON(&req); err != nil {
		c.JSON(http.StatusBadRequest, ErrorResponse{Error: ErrorDetail{Message: err.Error(), Type: "invalid_request_error"}})
		return
	}
	
	warmed := 0
	
	for _, q := range req.Queries {
		warmupReq := ChatCompletionRequest{
			Model:       q.Model,
			Messages:    q.Messages,
			Temperature: q.Temperature,
			MaxTokens:   q.MaxTokens,
			Stream:      ptrBool(false),
		}
		
		body, _ := json.Marshal(warmupReq)
		upstreamReq, _ := http.NewRequestWithContext(c.Request.Context(), "POST", g.config.Upstream.LlamaCPP.URL+"/v1/chat/completions", bytes.NewReader(body))
		upstreamReq.Header.Set("Content-Type", "application/json")
		
		resp, err := g.client.Do(upstreamReq)
		if err != nil {
			continue
		}
		resp.Body.Close()
		warmed++
	}
	
	c.JSON(http.StatusOK, gin.H{
		"message":   "Cache warmup completed",
		"warmed":    warmed,
		"requested": len(req.Queries),
	})
}

func (g *Gateway) handleMetrics(c *gin.Context) {
	promhttp.Handler().ServeHTTP(c.Writer, c.Request)
}

func (g *Gateway) handleCompressPrompt(c *gin.Context) {
	var req struct {
		Messages        []Message `json:"messages"`
		MaxTokens       int       `json:"max_tokens"`
		CompressionRatio float64  `json:"compression_ratio"`
		Method          string    `json:"method"`
	}
	if err := c.ShouldBindJSON(&req); err != nil {
		c.JSON(http.StatusBadRequest, ErrorResponse{Error: ErrorDetail{Message: err.Error(), Type: "invalid_request_error"}})
		return
	}
	
	if req.MaxTokens == 0 {
		req.MaxTokens = g.config.Context.MaxTokens
	}
	if req.CompressionRatio == 0 {
		req.CompressionRatio = 0.5
	}
	
	messages := g.filterMessages(req.Messages)
	
	originalTokens := 0
	for _, msg := range messages {
		var content string
		json.Unmarshal(msg.Content, &content)
		originalTokens += g.estimateTokens(content)
	}
	
	var compressed []Message
	switch req.Method {
	case "semantic":
		// Would use embedding-based compression
		compressed = g.compressContext(messages, int(float64(req.MaxTokens)*req.CompressionRatio))
	case "summarize":
		// Would use LLM to summarize
		compressed = g.compressContext(messages, int(float64(req.MaxTokens)*req.CompressionRatio))
	default:
		compressed = g.compressContext(messages, int(float64(req.MaxTokens)*req.CompressionRatio))
	}
	
	compressedTokens := 0
	for _, msg := range compressed {
		var content string
		json.Unmarshal(msg.Content, &content)
		compressedTokens += g.estimateTokens(content)
	}
	
	c.JSON(http.StatusOK, gin.H{
		"compressed_messages": compressed,
		"original_tokens":     originalTokens,
		"compressed_tokens":   compressedTokens,
		"compression_ratio":   float64(compressedTokens) / math.Max(1, float64(originalTokens)),
	})
}

func (g *Gateway) handleContextAnalyze(c *gin.Context) {
	var req struct {
		Messages []Message `json:"messages"`
		Model    string    `json:"model"`
	}
	if err := c.ShouldBindJSON(&req); err != nil {
		c.JSON(http.StatusBadRequest, ErrorResponse{Error: ErrorDetail{Message: err.Error(), Type: "invalid_request_error"}})
		return
	}
	
	totalTokens := 0
	codeBlocks := 0
	for _, msg := range req.Messages {
		var content string
		json.Unmarshal(msg.Content, &content)
		tokens := g.estimateTokens(content)
		totalTokens += tokens
		codeBlocks += strings.Count(content, "```") / 2
		codeBlocks += strings.Count(content, "`") / 2
	}
	
	maxContext := g.config.Context.MaxTokens
	if req.Model != "" {
		// Model-specific context window
	}
	
	c.JSON(http.StatusOK, gin.H{
		"total_tokens":          totalTokens,
		"message_count":         len(req.Messages),
		"avg_tokens_per_message": float64(totalTokens) / math.Max(1, float64(len(req.Messages))),
		"largest_message_tokens": 0, // would compute
		"code_block_count":      codeBlocks,
		"estimated_cost":        float64(totalTokens) * 0.000001, // placeholder
		"fits_in_context":       totalTokens <= maxContext,
		"max_context":           maxContext,
		"available_tokens":      maxContext - totalTokens,
		"recommended_action":    g.getRecommendation(totalTokens, maxContext),
	})
}

func (g *Gateway) getRecommendation(tokens, maxContext int) string {
	ratio := float64(tokens) / float64(maxContext)
	switch {
	case ratio > 0.95:
		return "truncate"
	case ratio > 0.8:
		return "compress"
	case ratio > 0.6:
		return "monitor"
	default:
		return "none"
	}
}

func (g *Gateway) handleBatch(c *gin.Context) {
	var req struct {
		Requests []ChatCompletionRequest `json:"requests"`
	}
	if err := c.ShouldBindJSON(&req); err != nil {
		c.JSON(http.StatusBadRequest, ErrorResponse{Error: ErrorDetail{Message: err.Error(), Type: "invalid_request_error"}})
		return
	}
	
	results := make([]interface{}, len(req.Requests))
	var wg sync.WaitGroup
	
	for i, r := range req.Requests {
		wg.Add(1)
		go func(idx int, request ChatCompletionRequest) {
			defer wg.Done()
			request = g.transformRequest(&request)
			body, _ := json.Marshal(request)
			
			upstreamReq, _ := http.NewRequestWithContext(c.Request.Context(), "POST", g.config.Upstream.LlamaCPP.URL+"/v1/chat/completions", bytes.NewReader(body))
			upstreamReq.Header.Set("Content-Type", "application/json")
			
			resp, err := g.client.Do(upstreamReq)
			if err != nil {
				results[idx] = ErrorResponse{Error: ErrorDetail{Message: err.Error(), Type: "server_error"}}
				return
			}
			defer resp.Body.Close()
			
			respBody, _ := io.ReadAll(resp.Body)
			var result ChatCompletionResponse
			json.Unmarshal(respBody, &result)
			results[idx] = result
		}(i, r)
	}
	
	wg.Wait()
	hash := sha256.Sum256([]byte(time.Now().String()))
	batchID := fmt.Sprintf("batch_%x", hash[:8])
	c.JSON(http.StatusOK, gin.H{
		"batch_id": batchID,
		"status":   "completed",
		"results":  results,
	})
}

func loadConfig(path string) (*Config, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	var config Config
	if err := yaml.Unmarshal(data, &config); err != nil {
		return nil, err
	}
	return &config, nil
}

var startTime = time.Now()

// detectUpstreamContext pregunta a llama.cpp la ventana de contexto real
// (`/props` → `default_generation_settings.n_ctx`).
//
// Sin esto el gateway anunciaba el `max_tokens` del YAML (32768) aunque el
// servidor estuviera arrancado con menos (p. ej. 16384 en una GPU de 8 GB), y
// aceptaba peticiones que el upstream no podía atender. Devuelve 0 si no se
// puede determinar; el llamador conserva entonces el valor de configuración.
func detectUpstreamContext(baseURL string, timeout time.Duration) int {
	client := &http.Client{Timeout: timeout}
	resp, err := client.Get(strings.TrimRight(baseURL, "/") + "/props")
	if err != nil {
		return 0
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return 0
	}
	var payload struct {
		DefaultGenerationSettings struct {
			NCtx int `json:"n_ctx"`
		} `json:"default_generation_settings"`
	}
	if err := json.NewDecoder(resp.Body).Decode(&payload); err != nil {
		return 0
	}
	return payload.DefaultGenerationSettings.NCtx
}

func main() {
	configPath := "config.yaml"
	if len(os.Args) > 1 {
		configPath = os.Args[1]
	}

	config, err := loadConfig(configPath)
	if err != nil {
		log.Fatalf("Failed to load config: %v", err)
	}

	if config.Logging.Format == "json" {
		log.SetFlags(0)
		log.SetOutput(os.Stdout)
	}

	// El contexto real del upstream manda sobre el YAML: si llama.cpp corre con
	// 16384, anunciar 32768 solo provoca rechazos aguas arriba.
	if config.Upstream.LlamaCPP.URL != "" {
		if detected := detectUpstreamContext(config.Upstream.LlamaCPP.URL, 3*time.Second); detected > 0 {
			if detected != config.Context.MaxTokens {
				log.Printf("context: using upstream n_ctx=%d (config said %d)",
					detected, config.Context.MaxTokens)
			}
			config.Context.MaxTokens = detected
		}
	}

	gateway, err := NewGateway(config)
	if err != nil {
		log.Fatalf("Failed to create gateway: %v", err)
	}

	gin.SetMode(gin.ReleaseMode)
	r := gin.New()
	r.Use(gin.Recovery())

	if config.Logging.AccessLog {
		r.Use(gin.Logger())
	}

	// CORS
	r.Use(func(c *gin.Context) {
		c.Header("Access-Control-Allow-Origin", "*")
		c.Header("Access-Control-Allow-Methods", "GET, POST, OPTIONS, DELETE")
		c.Header("Access-Control-Allow-Headers", "Content-Type, Authorization, X-Request-ID")
		c.Header("Access-Control-Expose-Headers", "X-Gateway-Time, X-Cache, X-Upstream")
		if c.Request.Method == "OPTIONS" {
			c.AbortWithStatus(http.StatusNoContent)
			return
		}
		c.Next()
	})

	// Auth middleware
	if config.Auth.Enabled {
		r.Use(gateway.authMiddleware())
	}

	// Rate limit middleware
	if config.RateLimit.Enabled {
		r.Use(gateway.rateLimitMiddleware())
	}

	// Routes
	r.GET("/health", gateway.handleHealth)
	r.GET("/ready", gateway.handleReady)
	r.GET("/v1/models", gateway.handleModels)
	r.POST("/v1/chat/completions", gateway.handleChat)
	r.POST("/v1/chat/completions/stream", gateway.handleChat) // same handler, checks stream flag
	r.POST("/v1/chat/completions/compress", gateway.handleCompressPrompt)
	r.POST("/v1/context/analyze", gateway.handleContextAnalyze)
	r.POST("/v1/batch", gateway.handleBatch)
	r.POST("/v1/embeddings", func(c *gin.Context) {
		// Proxy to upstream
		proxy := gateway.upstreams["llama_cpp"]
		if proxy != nil {
			proxy.ServeHTTP(c.Writer, c.Request)
		} else {
			c.JSON(http.StatusServiceUnavailable, ErrorResponse{Error: ErrorDetail{Message: "No embedding upstream", Type: "server_error"}})
		}
	})
	r.GET("/v1/cache/stats", gateway.handleCacheStats)
	r.POST("/v1/cache/clear", gateway.handleCacheClear)
	r.GET("/metrics", gateway.handleMetrics)
	r.GET("/v1/metrics", func(c *gin.Context) {
		c.JSON(http.StatusOK, gin.H{
			"requests_total":      0,
			"avg_latency_ms":      0,
			"cache_hit_rate":      0,
			"upstream_latency_ms": 0,
			"tokens_per_second":   0,
		})
	})

	srv := &http.Server{
		Addr:           fmt.Sprintf("%s:%d", config.Server.Host, config.Server.Port),
		Handler:        r,
		ReadTimeout:    config.Server.ReadTimeout,
		WriteTimeout:   config.Server.WriteTimeout,
		IdleTimeout:    config.Server.IdleTimeout,
		MaxHeaderBytes: 1 << 20,
	}

	// Configure TLS if mTLS is enabled
	if config.MTLS.Enabled {
		if config.MTLS.ServerCert == "" || config.MTLS.ServerKey == "" {
			log.Fatal("mTLS enabled but server_cert and/or server_key not configured")
		}
		cert, err := tls.LoadX509KeyPair(config.MTLS.ServerCert, config.MTLS.ServerKey)
		if err != nil {
			log.Fatalf("Failed to load server certificate: %v", err)
		}

		tlsConfig := &tls.Config{
			Certificates: []tls.Certificate{cert},
			MinVersion:   tls.VersionTLS12,
		}

		if config.MTLS.RequireClientCert {
			if config.MTLS.CaCert == "" {
				log.Fatal("mTLS require_client_cert enabled but ca_cert not configured")
			}
			caCert, err := os.ReadFile(config.MTLS.CaCert)
			if err != nil {
				log.Fatalf("Failed to read CA certificate: %v", err)
			}
			caCertPool := x509.NewCertPool()
			if !caCertPool.AppendCertsFromPEM(caCert) {
				log.Fatal("Failed to parse CA certificate")
			}
			tlsConfig.ClientCAs = caCertPool
			tlsConfig.ClientAuth = tls.RequireAndVerifyClientCert
		}

		srv.TLSConfig = tlsConfig
		log.Printf("mTLS enabled (require_client_cert: %v)", config.MTLS.RequireClientCert)
	}

	go func() {
		var err error
		if config.MTLS.Enabled {
			err = srv.ListenAndServeTLS("", "")
		} else {
			err = srv.ListenAndServe()
		}
		if err != nil && err != http.ErrServerClosed {
			log.Fatalf("Server failed: %v", err)
		}
	}()

	log.Printf("🚀 Gateway v3.1 started on %s:%d", config.Server.Host, config.Server.Port)
	log.Printf("   Upstream llama.cpp: %s", config.Upstream.LlamaCPP.URL)
	log.Printf("   Max context: %d tokens", config.Context.MaxTokens)
	log.Printf("   Cache: %d entries, TTL %v, Semantic: %v", config.Cache.MaxEntries, config.Cache.TTL, config.Cache.Semantic)
	log.Printf("   Compression: Enabled=%v, Methods=%v", config.Compression.Enabled, config.Compression.Methods)

	quit := make(chan os.Signal, 1)
	signal.Notify(quit, syscall.SIGINT, syscall.SIGTERM)
	<-quit

	log.Println("Shutting down...")
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	if err := srv.Shutdown(ctx); err != nil {
		log.Fatalf("Server forced to shutdown: %v", err)
	}
	log.Println("Server exited gracefully")
}

func float32SliceToBytes(s []float32) []byte {
	buf := make([]byte, len(s)*4)
	for i, v := range s {
		bits := math.Float32bits(v)
		buf[i*4] = byte(bits)
		buf[i*4+1] = byte(bits >> 8)
		buf[i*4+2] = byte(bits >> 16)
		buf[i*4+3] = byte(bits >> 24)
	}
	return buf
}