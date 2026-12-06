package main

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"testing"
)

// chatResponse builds a ChatCompletionResponse with the given tokens/logprobs.
func chatResponse(content string, tokens []TokenLogProb) ChatCompletionResponse {
	raw, _ := json.Marshal(content)
	return ChatCompletionResponse{
		ID:      "test",
		Object:  "chat.completion",
		Created: 1,
		Model:   "test-model",
		Choices: []ChatChoice{
			{
				Index:        0,
				Message:      Message{Role: "assistant", Content: raw},
				FinishReason: "stop",
				Logprobs:     &LogProbs{Content: tokens},
			},
		},
	}
}

func writeJSON(t *testing.T, w http.ResponseWriter, v interface{}) {
	t.Helper()
	w.Header().Set("Content-Type", "application/json")
	if err := json.NewEncoder(w).Encode(v); err != nil {
		t.Fatalf("encode response: %v", err)
	}
}

func newTestRequest() *ChatCompletionRequest {
	raw, _ := json.Marshal("fix the parser")
	return &ChatCompletionRequest{
		Model:    "target-model",
		Messages: []Message{{Role: "user", Content: raw}},
	}
}

func newTestDecoder(t *testing.T, draftURL, targetURL string) *SpeculativeDecoder {
	t.Helper()
	decoder := NewSpeculativeDecoder(SpeculativeConfig{
		Enabled:         true,
		DraftModel:      "draft-model",
		MaxDraftTokens:  4,
		AcceptThreshold: 0.5,
		MaxRetries:      1,
		NumDraftModels:  1,
	}, targetURL)
	decoder.draftURLs[0] = draftURL
	return decoder
}

func TestSpeculativeDraftURLsDefault(t *testing.T) {
	os.Unsetenv("LAI_SPECULATIVE_DRAFT_URLS")
	urls := speculativeDraftURLs(2)
	if urls[0] != "http://localhost:8081/v1/chat/completions" {
		t.Fatalf("unexpected first URL: %q", urls[0])
	}
	if urls[1] != "http://localhost:8082/v1/chat/completions" {
		t.Fatalf("unexpected second URL: %q", urls[1])
	}
}

func TestSpeculativeDraftURLsOverrideReusesLast(t *testing.T) {
	t.Setenv("LAI_SPECULATIVE_DRAFT_URLS", " http://127.0.0.1:9001/v1/chat/completions , ")
	urls := speculativeDraftURLs(2)
	want := "http://127.0.0.1:9001/v1/chat/completions"
	if urls[0] != want || urls[1] != want {
		t.Fatalf("override not applied: %#v", urls)
	}
}

func TestGenerateDraftTokensReadsLogprobsAndClampsMax(t *testing.T) {
	var gotModel string
	var gotMax int
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var req ChatCompletionRequest
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			t.Errorf("decode request: %v", err)
		}
		gotModel = req.Model
		if req.MaxTokens != nil {
			gotMax = *req.MaxTokens
		}
		writeJSON(t, w, chatResponse("ab", []TokenLogProb{
			{Token: "a", Logprob: -0.1},
			{Token: "b", Logprob: -0.2},
		}))
	}))
	defer server.Close()

	decoder := newTestDecoder(t, server.URL, server.URL)
	// maxTokens > MaxDraftTokens debe recortarse a 4.
	tokens, err := decoder.GenerateDraftTokens(context.Background(), newTestRequest(), 99)
	if err != nil {
		t.Fatalf("GenerateDraftTokens: %v", err)
	}
	if gotModel != "draft-model" {
		t.Fatalf("draft model = %q", gotModel)
	}
	if gotMax != 4 {
		t.Fatalf("max_tokens = %d, want 4", gotMax)
	}
	if len(tokens) != 2 || tokens[0].TokenText != "a" || tokens[1].LogProb != -0.2 {
		t.Fatalf("unexpected tokens: %#v", tokens)
	}
	_, _, total, _ := decoder.Stats()
	if total != 2 {
		t.Fatalf("totalDraftTokens = %d, want 2", total)
	}
}

func TestVerifyDraftTokensAcceptsThenRejectsAtThreshold(t *testing.T) {
	// draft logprob -1.0; target -0.1 => ratio exp(0.9) > 0.5 -> acepta.
	// segundo: draft -5.0; target -10.0 => ratio exp(-5) < 0.5 y target < draft -> rechaza.
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		writeJSON(t, w, chatResponse("ab", []TokenLogProb{
			{Token: "a", Logprob: -0.1},
			{Token: "b", Logprob: -10.0},
		}))
	}))
	defer server.Close()

	decoder := newTestDecoder(t, server.URL, server.URL)
	draft := []DraftToken{
		{TokenText: "a", LogProb: -1.0},
		{TokenText: "b", LogProb: -5.0},
	}
	accepted, acceptance, err := decoder.VerifyDraftTokens(context.Background(), newTestRequest(), draft)
	if err != nil {
		t.Fatalf("VerifyDraftTokens: %v", err)
	}
	if len(accepted) != 1 || accepted[0] != "a" {
		t.Fatalf("accepted = %#v, want [a]", accepted)
	}
	if len(acceptance) != 2 || !acceptance[0] || acceptance[1] {
		t.Fatalf("acceptance = %#v, want [true false]", acceptance)
	}
	accepts, rejects, _, _ := decoder.Stats()
	if accepts != 1 || rejects != 1 {
		t.Fatalf("stats accept=%d reject=%d", accepts, rejects)
	}
}

func TestGenerateWithSpeculationFallsBackWhenNoDraftTokens(t *testing.T) {
	draft := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		// Sin logprobs y con contenido vacío: no hay borradores.
		writeJSON(t, w, chatResponse("", nil))
	}))
	defer draft.Close()

	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		writeJSON(t, w, chatResponse("fallback answer", nil))
	}))
	defer target.Close()

	decoder := newTestDecoder(t, draft.URL, target.URL)
	resp, err := decoder.GenerateWithSpeculation(context.Background(), newTestRequest())
	if err != nil {
		t.Fatalf("GenerateWithSpeculation: %v", err)
	}
	var content string
	if err := json.Unmarshal(resp.Choices[0].Message.Content, &content); err != nil {
		t.Fatalf("decode content: %v", err)
	}
	if content != "fallback answer" {
		t.Fatalf("content = %q", content)
	}
}

func TestGenerateWithSpeculationAllAccepted(t *testing.T) {
	draft := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		writeJSON(t, w, chatResponse("ab", []TokenLogProb{
			{Token: "a", Logprob: -1.0},
			{Token: "b", Logprob: -1.0},
		}))
	}))
	defer draft.Close()

	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		writeJSON(t, w, chatResponse("ab", []TokenLogProb{
			{Token: "a", Logprob: -0.1},
			{Token: "b", Logprob: -0.1},
		}))
	}))
	defer target.Close()

	decoder := newTestDecoder(t, draft.URL, target.URL)
	resp, err := decoder.GenerateWithSpeculation(context.Background(), newTestRequest())
	if err != nil {
		t.Fatalf("GenerateWithSpeculation: %v", err)
	}
	var content string
	if err := json.Unmarshal(resp.Choices[0].Message.Content, &content); err != nil {
		t.Fatalf("decode content: %v", err)
	}
	if content != "ab" {
		t.Fatalf("content = %q, want ab", content)
	}
	if resp.Usage == nil || resp.Usage.CompletionTokens != 2 {
		t.Fatalf("usage = %#v", resp.Usage)
	}
}
