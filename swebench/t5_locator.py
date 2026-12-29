#!/usr/bin/env python3
"""Localizador simbolico T5 (Python 3.6+): tokens con IDF + AST spans."""
import ast
import io
import math
import os
import re
import sys
import tokenize

SKIP_DIRS = {'.git', '.hg', '.svn', 'build', 'dist', '.tox', '.venv', 'venv',
             '__pycache__', 'node_modules', 'docs', 'doc', 'examples', 'example',
             'tests', 'test', 'benchmarks'}
MAX_FILE_BYTES = 500000
MAX_FILES = 12000
GENERIC_NAMES = {
    '__init__', '__call__', '__str__', '__repr__', '__iter__', '__len__',
    'fit', 'transform', 'predict', 'predict_proba', 'get_params', 'set_params',
    'fit_transform', 'get', 'set', 'update', 'create', 'delete', 'save',
    'main', 'run', 'setup', 'teardown', 'test', 'process', 'check', 'validate',
    'render', 'parse', 'load', 'dump', 'read', 'write', 'open', 'close',
    'describe', 'description', 'evaluate', 'fill', 'right', 'report',
}
# Palabras vacías del localizador (fuente legible; set() sobre split
# evita el literal gigante y sus duplicados semánticos).
_STOPWORDS_SRC = '''
a an the and or of to in on for with from by as at is are was were be been being this that these those it its if then else when while how what which who whom whose why where can could should would may might must do does did done have has had having not no yes true false none null use used using user users make makes made get gets got set sets setting into than too also just only very more most less least such same other others some any all each every both few many much value values data result results return returns returned error errors issue issues bug bugs problem problems expected actual behavior behaviour code example examples test tests testing current function functions method methods class classes module modules file files line lines list lists dict set tuple string strings int float bool object objects type types new old add adds added remove removes change changes changed support supports supported implement implements implemented following follow works work working case cases need needs needed like see also notes note please report summary description additional context expected results steps reproduce reproduction version versions running run expected actual outcome output foo bar baz import from print def return none true false self str len range open with as in is not and or if else for while try except pass lambda yield assert raise continue break async await nonlocal global del os sys re json numpy np plt pyplot matplotlib sklearn sympy pickle name main args kwargs windows linux macos macosx darwin python conda anaconda intel amd64 x86_64 sp0 msc blas lib_dirs cblas_libs numpy scipy pandas cython pip install requirements txt html rst github git clone https http com org www
'''
STOPWORDS = set(_STOPWORDS_SRC.split())
FENCE_RE = re.compile(r'```[^\n]*\n(.*?)```', re.S)
BACKTICK_RE = re.compile(r'`([^`\n]+)`')
IDENT_RE = re.compile(r'[A-Za-z_][A-Za-z0-9_]*')
PATH_RE = re.compile(r'((?:[A-Za-z0-9_.-]+/)+[A-Za-z0-9_.-]+\.py)')


def issue_text(problem):
    if 'ISSUE:' in problem:
        return problem.split('ISSUE:', 1)[1]
    return problem


def strip_html_comments(text):
    return re.sub(r'<!--.*?-->', ' ', text, flags=re.S)


def extract_path_hints(text):
    hints = []
    seen = set()
    for m in PATH_RE.finditer(text):
        p = m.group(1)
        # Normalizar enlaces GitHub blob/<sha>/<path>
        bm = re.search(r'/blob/[0-9a-fA-F]+/(.+\.py)$', p)
        if bm:
            p = bm.group(1)
        if any(seg in p for seg in ('site-packages/', 'dist-packages/')) or p.startswith(
                ('Users/', 'home/', 'opt/', 'usr/', 'var/', 'tmp/')):
            continue
        if p.split('/')[0] in ('examples', 'example', 'docs', 'doc', 'samples', 'benchmarks'):
            continue
        tail = text[m.end():m.end() + 100]
        start_line = rest_line = None
        lm = re.match(r'#L(\d+)(?:-L?(\d+))?', tail)
        if lm:
            start_line = int(lm.group(1))
            rest_line = int(lm.group(2)) if lm.group(2) else start_line
        else:
            nm = re.search(r'(?:line|lines|in)\s+(\d{1,6})(?:\s*[-,]\s*(\d{1,6}))?', tail, re.I)
            if nm:
                start_line = int(nm.group(1))
                rest_line = int(nm.group(2)) if nm.group(2) else start_line
        key = (p, start_line, rest_line)
        if key not in seen:
            seen.add(key)
            hints.append(key)
    return hints


def add_token(tokens, tok, weight):
    tok = tok.strip()
    if not tok:
        return
    if len(tok) < 2:
        return
    low = tok.lower()
    if low in STOPWORDS:
        return
    if low.startswith('__') and low.endswith('__'):
        pass
    if low not in tokens or tokens[low] < weight:
        tokens[low] = weight


def strip_urls_and_shell(text):
    text = re.sub(r'https?://\S+', ' ', text)
    out = []
    for line in text.splitlines():
        s = line.strip()
        if s.startswith('>>>') or s.startswith('...'):
            # Conservar el codigo de los ejemplos doctest: contiene clases y
            # metodos reales del issue (p. ej. Point.distance en sympy-11618).
            s = s[3:].strip()
            if s:
                out.append(s)
            continue
        if s.startswith('$ ') or s.startswith('In [') or s.startswith('Out['):
            continue
        out.append(line)
    return '\n'.join(out)


def issue_signals(problem):
    raw = issue_text(problem)
    clean = strip_html_comments(raw)
    tokens = {}
    strong = set()
    paths = extract_path_hints(clean)

    def mark_strong(tok):
        low = tok.lower()
        if len(low) >= 2 and low not in STOPWORDS:
            strong.add(low)

    # fenced blocks: los identificadores de codigo son contrato del issue
    nonfence = clean
    for block in FENCE_RE.findall(clean):
        nonfence = nonfence.replace(block, ' ')
        block2 = strip_urls_and_shell(block)
        for m in IDENT_RE.finditer(block2):
            tok = m.group(0)
            low = tok.lower()
            prev = block2[m.start() - 1] if m.start() > 0 else ''
            after = block2[m.end():m.end() + 2]
            code_like = (tok[0].isupper() or any(c.isupper() for c in tok[1:]) or
                         '_' in tok or tok.isupper())
            is_member = prev == '.' or after.startswith('(')
            w = 2.0
            if code_like:
                w = 4.5
                mark_strong(tok)
            if is_member:
                w = max(w, 4.0)
                mark_strong(tok)
            add_token(tokens, tok, w)
            for part in tok.strip('_').split('_'):
                if len(part) >= 3:
                    add_token(tokens, part, 1.2)

    # inline backticks
    for inner in BACKTICK_RE.findall(nonfence):
        for tok in IDENT_RE.findall(inner):
            add_token(tokens, tok, 8.0)
            mark_strong(tok)
        for part in re.split(r'[.\s]+', inner):
            if re.match(r'^[A-Za-z_][A-Za-z0-9_]*$', part):
                add_token(tokens, part, 8.0)
                mark_strong(part)

    # title: primera linea con contenido, conservando el codigo entre backticks
    title_source = strip_urls_and_shell(nonfence.replace('`', ' '))
    title_text = ''
    for line in title_source.splitlines():
        s = line.strip()
        if not s:
            continue
        if s.startswith('#') and len(s) > 90:
            continue
        title_text = s
        break
    title_tokens = set()
    for m in re.finditer(r'[A-Za-z_][A-Za-z0-9_]*', title_text):
        tok = m.group(0)
        low = tok.lower()
        if len(tok) < 2:
            continue
        title_tokens.add(low)
        code_like = (tok[0].isupper() or any(c.isupper() for c in tok[1:]) or
                     '_' in tok or tok.isupper())
        # El titulo es contrato principal del issue: pesa mas que una mencion
        # inline o de bloque (medido: SimpleImputer ganaba a IterativeImputer).
        w = 11.0 if code_like else 5.0
        add_token(tokens, tok, w)
        if low not in STOPWORDS:
            strong.add(low)
        if '_' in tok and not tok.startswith('__'):
            stripped = tok.strip('_')
            if stripped != tok:
                add_token(tokens, stripped, w * 0.5)

    prose = BACKTICK_RE.sub(' ', nonfence)
    prose = strip_urls_and_shell(prose)
    for m in re.finditer(r'[A-Za-z_][A-Za-z0-9_]*', prose):
        tok = m.group(0)
        low = tok.lower()
        if len(tok) < 2:
            continue
        rest = prose[m.end():m.end() + 2]
        code_like = (any(c.isupper() for c in tok[1:]) or '_' in tok or tok.isupper()
                     or rest.startswith('('))
        w = 5.0 if code_like else 1.0
        add_token(tokens, tok, w)
        if code_like:
            mark_strong(tok)
        if '_' in tok and not tok.startswith('__'):
            stripped = tok.strip('_')
            if stripped != tok:
                add_token(tokens, stripped, w * 0.6)
    return {'tokens': tokens, 'paths': paths, 'raw': raw, 'title': title_tokens,
            'strong': strong}

def indent_len(line):
    stripped = line.lstrip(' \t')
    pre = line[:len(line) - len(stripped)]
    return len(pre.expandtabs(4))


def protected_rows(src):
    rows = set()
    lines = src.splitlines()
    try:
        toks = list(tokenize.generate_tokens(io.StringIO(src).readline))
    except Exception:
        return rows
    depth = 0
    start = None
    for tok in toks:
        if tok.type == tokenize.STRING and tok.start[0] != tok.end[0]:
            for r in range(tok.start[0] + 1, tok.end[0] + 1):
                rows.add(r)
        if tok.type == tokenize.OP and tok.string in '([{':
            if depth == 0:
                start = tok.start[0]
            depth += 1
        elif tok.type == tokenize.OP and tok.string in ')]}':
            if depth > 0:
                depth -= 1
                if depth == 0 and start is not None:
                    for r in range(start + 1, tok.end[0] + 1):
                        rows.add(r)
                    start = None
    for idx, line in enumerate(lines):
        if line.rstrip().endswith('\\'):
            rows.add(idx + 2)
    return rows


def block_span(lines, start_line, protected):
    base = indent_len(lines[start_line - 1])
    last = start_line
    for idx in range(start_line, len(lines)):
        lineno = idx + 1
        line = lines[idx]
        if lineno in protected:
            if line.strip():
                last = lineno
            continue
        stripped = line.strip()
        if not stripped or stripped.startswith('#'):
            continue
        if indent_len(line) <= base:
            break
        last = lineno
    return start_line, last


def _def_start_line(lines, lineno):
    """Primera linea `def`/`class` tras decoradores.

    En Python 3.6/3.7 el AST puede dar la linea del decorador como `lineno`
    (p. ej. matplotlib 3.7): sin esto el span queda en 1 linea y se pierde el
    cuerpo real del metodo.
    """
    idx = max(1, lineno)
    limit = min(len(lines), lineno + 12)
    while idx <= limit:
        stripped = lines[idx - 1].lstrip()
        if re.match(r'(async\s+def|def|class)\b', stripped):
            return idx
        if stripped.startswith('@') or not stripped:
            idx += 1
            continue
        break
    return max(1, lineno)


def parse_defs(src):
    try:
        tree = ast.parse(src)
    except SyntaxError:
        return []
    lines = src.splitlines()
    protected = protected_rows(src)
    out = []

    def walk(nodes, cls_name, cls_node):
        for node in nodes:
            if isinstance(node, ast.ClassDef):
                start = _def_start_line(lines, node.lineno)
                s, e = block_span(lines, start, protected)
                bases = []
                for b in node.bases:
                    if isinstance(b, ast.Name):
                        bases.append(b.id)
                    elif isinstance(b, ast.Attribute):
                        bases.append(b.attr)
                rec = {'kind': 'class', 'name': node.name, 'cls': cls_name,
                       'lineno': s, 'end': e, 'node': node, 'bases': bases,
                       'parent_class': cls_node.name if cls_node else None,
                       'params': []}
                out.append(rec)
                walk(node.body, node.name, node)
            elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                start = _def_start_line(lines, node.lineno)
                s, e = block_span(lines, start, protected)
                params = []
                args = node.args
                for a in list(getattr(args, 'args', [])) + list(getattr(args, 'kwonlyargs', [])):
                    if hasattr(a, 'arg'):
                        params.append(a.arg)
                rec = {'kind': 'method' if cls_name else 'func', 'name': node.name,
                       'cls': cls_name, 'lineno': s, 'end': e, 'node': node,
                       'params': params, 'bases': []}
                out.append(rec)
                walk(node.body, None, None)
    walk(tree.body, None, None)
    return out


def iter_files(root):
    count = 0
    for dirpath, dirnames, filenames in os.walk(str(root)):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS and not d.startswith('.'))
        for name in sorted(filenames):
            if not name.endswith('.py'):
                continue
            path = os.path.join(dirpath, name)
            try:
                if os.path.getsize(path) > MAX_FILE_BYTES:
                    continue
            except OSError:
                continue
            rel = os.path.relpath(path, str(root)).replace(os.sep, '/')
            yield path, rel
            count += 1
            if count >= MAX_FILES:
                return


def path_matches_rel(rel, path):
    rel_l = rel.lower()
    p_l = path.lower()
    if rel_l == p_l or rel_l.endswith('/' + p_l) or p_l.endswith('/' + rel_l):
        return True
    parts = p_l.split('/')
    for i in range(1, len(parts)):
        cand = '/'.join(parts[i:])
        if rel_l == cand or rel_l.endswith('/' + cand):
            return True
    return False


def token_in_text(tok, low):
    # boundary-ish matching for identifier tokens
    return tok in low


def count_occ(tok, low):
    c = low.count(tok)
    return c


def score_file(text, rel, tokens, weights, hints):
    score = 0.0
    rel_l = rel.lower()
    stem = os.path.splitext(os.path.basename(rel))[0].lower()
    for p, _s, _e in hints:
        if path_matches_rel(rel, p):
            score += 900.0
            break
    low = text.lower()
    decl_lines = [ln.lower() for ln in text.splitlines()
                  if ln.lstrip().startswith(('def ', 'class ', 'async def '))]
    for tok, base in weights.items():
        if base <= 0:
            continue
        if tok in stem or tok in rel_l:
            score += 2.0 * base
        cnt = count_occ(tok, low)
        if cnt:
            score += base * (1.0 + math.log(min(cnt, 8)))
            if re.search(r'\b(def|class)\s+' + re.escape(tok) + r'\b', low):
                score += 5.0 * base
            else:
                for ln in decl_lines:
                    if tok in ln:
                        score += 2.0 * base
                        break
    return score


def build_weights(tokens, doc_freq, nfiles):
    weights = {}
    for tok, w in tokens.items():
        df = doc_freq.get(tok, 0)
        if df <= 0:
            continue
        idf = math.log((nfiles + 1.0) / (df + 1.0)) + 0.15
        idf = min(idf, 9.0)
        weights[tok] = w * idf
    return weights


def id_set(code):
    return {t.lower() for t in IDENT_RE.findall(code)}


def explicit_target(rel, defs, hints):
    for p, sline, _eline in hints:
        if sline is None or not path_matches_rel(rel, p):
            continue
        for d in defs:
            if d['kind'] in ('method', 'func') and d['lineno'] <= sline <= d['end']:
                return d
    return None


def analyze(root, problem, debug=True):
    signals = issue_signals(problem)
    tokens = signals['tokens']
    hints = signals['paths']
    files = []
    texts = {}
    doc_sets = {}
    doc_freq = dict.fromkeys(tokens, 0)
    for path, rel in iter_files(root):
        try:
            with open(path, 'rb') as fh:
                raw = fh.read()
            text = raw.decode('utf-8', 'replace')
        except OSError:
            continue
        files.append((path, rel))
        texts[rel] = text
        ids = id_set(text)
        doc_sets[rel] = ids
        for tok in tokens:
            if tok in ids:
                doc_freq[tok] += 1
    nfiles = len(files)
    weights = build_weights(tokens, doc_freq, nfiles)
    if debug:
        print('PATHS', hints)
        print('TOKENS', sorted(((t, round(w, 1), doc_freq.get(t, 0), round(weights.get(t, 0), 1))
                               for t, w in tokens.items()),
                              key=lambda x: -x[3])[:25])
    file_scores = []
    for path, rel in files:
        fs = score_file(texts[rel], rel, tokens, weights, hints)
        if fs > 0:
            file_scores.append((fs, rel, path))
    file_scores.sort(key=lambda x: -x[0])
    top_files = file_scores[:12]
    if debug:
        print('TOP FILES', [(round(s, 1), r) for s, r, _p in top_files[:10]])

    all_defs_by_rel = {}
    classes = []
    targets = []
    for fs, rel, path in top_files:
        text = texts[rel]
        defs = parse_defs(text)
        all_defs_by_rel[rel] = defs
        lines = text.splitlines()
        exp = explicit_target(rel, defs, hints)
        exp_key = None
        if exp is not None:
            exp_key = (exp['kind'], exp['cls'], exp['name'], exp['lineno'])
        for d in defs:
            code = '\n'.join(lines[d['lineno'] - 1:d['end']])
            ids = id_set(code)
            params = {p.lower() for p in d.get('params', [])}
            name_l = d['name'].lower()
            cls_l = (d['cls'] or '').lower()
            raw = 0.0
            if d['kind'] == 'class':
                # class scoring: name + bases + weak body evidence
                for tok, base in weights.items():
                    if name_l == tok:
                        raw += 4.5 * base
                        if tok in signals.get('title', set()):
                            raw += 2.0 * base
                    elif len(tok) >= 4 and tok in name_l:
                        raw += 1.5 * base
                        if tok in signals.get('title', set()):
                            raw += 0.8 * base
                    for b in d.get('bases', []):
                        bl = b.lower()
                        if bl == tok:
                            raw += 0.8 * base
                        elif len(tok) >= 4 and tok in bl:
                            raw += 0.3 * base
                # modest body token evidence
                for tok, base in weights.items():
                    if tok in ids:
                        raw += 0.08 * base
                if raw > 0:
                    classes.append({'rel': rel, 'path': path, 'kind': 'class',
                                    'cls': d['cls'], 'name': d['name'],
                                    'lineno': d['lineno'], 'end': d['end'],
                                    'code': code, 'score': raw,
                                    'bases': d.get('bases', []),
                                    'fs': fs})
                continue
            for tok, base in weights.items():
                in_title = tok in signals.get('title', set())
                if name_l == tok:
                    raw += 3.0 * base
                    if in_title:
                        raw += 2.0 * base
                elif len(tok) >= 4 and tok in name_l and name_l not in GENERIC_NAMES:
                    raw += 1.1 * base
                    if in_title:
                        raw += 0.6 * base
                if cls_l:
                    if cls_l == tok:
                        raw += 1.7 * base
                        if in_title:
                            raw += 1.5 * base
                    elif len(tok) >= 4 and tok in cls_l and cls_l not in GENERIC_NAMES:
                        raw += 0.6 * base
                        if in_title:
                            raw += 0.4 * base
                if tok in ids:
                    raw += 0.55 * base
                if tok in params:
                    raw += 0.75 * base
            nlines = max(1, d['end'] - d['lineno'] + 1)
            adj = raw * (30.0 / (30.0 + 0.35 * nlines))
            key = (d['kind'], d['cls'], d['name'], d['lineno'])
            explicit = key == exp_key
            if explicit:
                adj = max(adj, 500.0) + adj
            if adj > 0 or explicit:
                targets.append({'rel': rel, 'path': path, 'kind': d['kind'],
                                'cls': d['cls'], 'name': d['name'],
                                'lineno': d['lineno'], 'end': d['end'],
                                'code': code, 'score': adj, 'raw': raw,
                                'params': d.get('params', []), 'explicit': explicit,
                                'reason': 'explicit' if explicit else 'score',
                                'fs': fs})
        # also parse other top files for relations later? done above
    classes.sort(key=lambda x: -x['score'])
    targets.sort(key=lambda x: -x['score'])

    # Relation expansion: class methods for issue-named classes, base classes, callees
    parsed_by_name = {}
    parsed_by_rel_key = {}
    for rel, defs in all_defs_by_rel.items():
        for d in defs:
            if d['kind'] == 'class':
                parsed_by_name.setdefault(d['name'], []).append((rel, d))
            else:
                parsed_by_rel_key[(rel, d['cls'], d['name'])] = d
    # Ensure all methods in top candidate class files are available
    seen = {(t['rel'], t['kind'], t['cls'], t['name'], t['lineno']) for t in targets}
    added = []

    def add_related(rel, d, score, reason, path=None):
        key = (rel, d['kind'], d['cls'], d['name'], d['lineno'])
        if key in seen:
            for t in targets:
                if (t['rel'], t['kind'], t['cls'], t['name'], t['lineno']) == key:
                    t['score'] = max(t['score'], score)
                    t['reason'] = t['reason'] + '+' + reason if reason not in t['reason'] else t['reason']
                    break
            return
        seen.add(key)
        lines = texts[rel].splitlines()
        code = '\n'.join(lines[d['lineno'] - 1:d['end']])
        rec = {'rel': rel, 'path': path or os.path.join(str(root), rel),
               'kind': d['kind'], 'cls': d['cls'], 'name': d['name'],
               'lineno': d['lineno'], 'end': d['end'], 'code': code,
               'score': score, 'raw': 0.0, 'params': d.get('params', []),
               'explicit': False, 'reason': reason, 'fs': 0.0}
        targets.append(rec)
        added.append(rec)

    # 1) methods of classes whose name exactly matches a title/strong token
    strong_tokens = {t for t, w in tokens.items() if w >= 5.0}
    name_matched_classes = set()
    for c in classes[:12]:
        nl = c['name'].lower()
        if nl in strong_tokens or any(len(t) >= 4 and t in nl for t in strong_tokens):
            name_matched_classes.add((c['rel'], c['name']))
    for rel, defs in all_defs_by_rel.items():
        lines = texts[rel].splitlines()
        for d in defs:
            if d['kind'] in ('method', 'func'):
                parent_name = d['cls']
                if parent_name and (rel, parent_name) in name_matched_classes:
                    # only methods with some issue-token evidence or dunder init/transform
                    ids = id_set('\n'.join(lines[d['lineno'] - 1:d['end']]))
                    evidence = sum(base for tok, base in weights.items() if tok in ids)
                    if evidence > 0 or d['name'] in ('__init__', 'transform', 'fit', 'predict'):
                        add_related(rel, d, 25.0 + 0.25 * evidence + 5.0, 'class_method')

    # 2) base classes of top classes + their same-name methods
    for c in classes[:8]:
        for bname in c.get('bases', []):
            for brel, _bd in parsed_by_name.get(bname, []):
                for rel, defs in all_defs_by_rel.items():
                    if rel != brel:
                        continue
                    for d in defs:
                        if d['kind'] == 'method' and d['cls'] == bname and d['name'] in ('__init__',):
                            # find corresponding method name in child class? base __init__
                            add_related(rel, d, 70.0 + 0.15 * c['score'], 'base_class', path=c['path'])

    # 3) called/instantiated classes from top targets (e.g. Axes.annotate -> Annotation)
    for t in sorted(targets, key=lambda x: -x['score'])[:8]:
        code = t['code']
        names = set(re.findall(r'([A-Za-z_][A-Za-z0-9_]*)\s*\(', code))
        for name in names:
            for crel, _cdef in parsed_by_name.get(name, []):
                # class constructor and methods from this class
                for rel, defs in all_defs_by_rel.items():
                    if rel != crel:
                        continue
                    for d in defs:
                        if d['kind'] == 'method' and d['cls'] == name:
                            # add __init__ and public methods with matching issue tokens/params
                            ids = id_set('\n'.join(texts[rel].splitlines()[d['lineno'] - 1:d['end']]))
                            ev = sum(base for tok, base in weights.items() if tok in ids)
                            if d['name'] == '__init__' or ev > 0:
                                add_related(rel, d, 80.0 + 0.12 * t['score'] + 0.1 * ev,
                                            'callee', path=t['path'])

    # 4) if a target is in class with missing method matching code block token? class handling separate
    targets.sort(key=lambda x: -x['score'])
    # dedupe by rel/lines (multiple ast views?)
    uniq = []
    seen2 = set()
    for t in targets:
        key = (t['rel'], t['lineno'], t['end'], t['cls'], t['name'])
        if key in seen2:
            continue
        seen2.add(key)
        uniq.append(t)
    if debug:
        print('--- TOP CLASSES')
        for c in classes[:10]:
            print(f"{c['score']:.1f} {c['name']} {c['rel']}:{c['lineno']}-{c['end']} bases={c['bases']}")
        print('--- TOP TARGETS')
        for t in uniq[:20]:
            print(f"{t['score']:.1f} raw={t.get('raw', 0):.1f} {t['kind']} {t['cls'] or ''}.{t['name']} "
                  f"{t['rel']}:{t['lineno']}-{t['end']} ({t['end'] - t['lineno'] + 1} lines) "
                  f"{t['reason']}{' EXPLICIT' if t.get('explicit') else ''}")
    for rel, defs in all_defs_by_rel.items():
        path = os.path.join(str(root), rel)
        for d in defs:
            d['rel'] = rel
            d['path'] = path
    return {'signals': signals, 'weights': weights, 'files': file_scores,
            'classes': classes, 'targets': uniq, 'texts': texts,
            'defs_by_rel': all_defs_by_rel}


def main():
    root = sys.argv[1] if len(sys.argv) > 1 else '/testbed'
    issue_path = sys.argv[2] if len(sys.argv) > 2 else '/tmp/issue.txt'
    with open(issue_path, 'rb') as fh:
        problem = fh.read().decode('utf-8', 'replace')
    analyze(root, problem, debug=True)
    return 0


if __name__ == '__main__':
    sys.exit(main())


# ---------------------------------------------------------------------------
# Ranking enfocado T5 (Python 3.6 compatible)
# ---------------------------------------------------------------------------

MAX_FOCUS_LINES = 130
# Metodos demasiado genericos para elegirlos solo por coincidir con el titulo.
FOCUS_GENERIC_METHODS = set(GENERIC_NAMES) | {
    '__new__', '__getitem__', '__setitem__', '__call__', '__str__',
    '__repr__', '__iter__', '__len__', '__enter__', '__exit__',
    'predict', 'predict_proba', 'predict_log_proba', 'decision_function',
    'score', 'fit', 'transform', 'fit_transform', 'inverse_transform',
    'get_params', 'set_params', 'doprint', '_print', 'emptyPrinter',
}


def _focus_tokens_weights(analysis):
    signals = analysis['signals']
    raw = signals.get('tokens', {})
    weights = analysis.get('weights', {})
    return raw, weights


def _focus_evidence(code, weights, raw, min_raw=5.0):
    ids = {t.lower() for t in IDENT_RE.findall(code)}
    strong = 0.0
    weak = 0.0
    for tok, base in weights.items():
        if tok not in ids:
            continue
        if raw.get(tok, 0.0) >= min_raw:
            strong += base
        else:
            weak += base
    return strong, strong + 0.25 * weak


def _focus_lines_for(analysis, rel):
    key = '_focus_lines_cache'
    cache = analysis.get(key)
    if cache is None:
        cache = {}
        analysis[key] = cache
    if rel not in cache:
        cache[rel] = analysis['texts'][rel].splitlines()
    return cache[rel]


def _focus_span_code(analysis, rel, lineno, end):
    lines = _focus_lines_for(analysis, rel)
    return '\n'.join(lines[lineno - 1:end])


def _strip_name(name):
    return (name or '').lower().strip('_')


def _names_related(left, right, min_common=6):
    a = _strip_name(left)
    b = _strip_name(right)
    if not a or not b:
        return False
    if a == b:
        return True
    if len(a) >= 5 and len(b) >= 5 and (a.startswith(b) or b.startswith(a)):
        return True
    m = min(len(a), len(b))
    k = 0
    while k < m and a[k] == b[k]:
        k += 1
    return k >= min_common and k >= m - 2


def _strong_name_match(name, strong_tokens, generic=()):
    nl = _strip_name(name)
    if not nl or nl in generic:
        return False
    for tok in strong_tokens:
        if len(tok) < 3 or tok in generic:
            continue
        if _names_related(nl, tok):
            return True
    return False


def rank_focus(analysis):
    """Ordena clases y metodos/funciones candidatos para reparacion focal.

    Usa solo el enunciado publico y el codigo base: clases primarias por
    titulo/tokens fuertes, metodos base (herencia), metodos llamados y
    metodos distintivos con evidencia lexica. Devuelve (candidates, primary).
    """
    signals = analysis['signals']
    raw_tokens = signals.get('tokens', {})
    weights = analysis.get('weights', {})
    title = set(signals.get('title', set()))
    strong_tokens = set(signals.get('strong', set()))
    if not strong_tokens:
        strong_tokens = {t for t, w in raw_tokens.items() if w >= 5.0}
    classes = analysis.get('classes', [])
    defs_by_rel = analysis.get('defs_by_rel', {})
    targets = analysis.get('targets', [])

    all_methods = []
    class_defs = {}
    for rel, defs in defs_by_rel.items():
        for d in defs:
            if d.get('kind') == 'class':
                class_defs.setdefault(d['name'], []).append((rel, d))
            elif d.get('kind') in ('method', 'func'):
                all_methods.append((rel, d))

    def class_is_primary(c):
        if c.get('score', 0.0) < 8.0:
            return False
        return _strong_name_match(c['name'], strong_tokens, FOCUS_GENERIC_METHODS)

    matched = [c for c in classes if class_is_primary(c)]
    # Si una mencion fuerte (p. ej. Lasso dentro del issue de SparseCoder)
    # queda muy por debajo de la clase dominante, no la tratamos como primaria.
    primary = []
    primary_keys = set()
    if matched:
        top_score = max(c.get('score', 0.0) for c in matched)
        cutoff = 0.72 * top_score if top_score > 0 else 0.0
        best_by_name = {}
        for c in sorted(matched, key=lambda x: -x.get('score', 0.0)):
            if c.get('score', 0.0) < cutoff:
                continue
            name = c['name']
            if name in best_by_name:
                continue
            best_by_name[name] = c
            key = (c['rel'], name)
            if key in primary_keys:
                continue
            primary_keys.add(key)
            primary.append(c)
            if len(primary) >= 3:
                break
    primary_names = {c['name'] for c in primary}

    def method_name_hit(d):
        nl = d['name'].lower()
        if nl in FOCUS_GENERIC_METHODS or len(nl) < 4:
            return False
        if nl in title or nl in strong_tokens:
            return True
        for tok in strong_tokens:
            if len(tok) < 5 or tok in FOCUS_GENERIC_METHODS:
                continue
            if tok in nl or (len(nl) >= 5 and nl in tok):
                return True
        return False

    candidates = []
    seen_candidates = set()

    def add(rec, priority, reason, code=None, rel=None, path=None, cls=None,
            name=None, lineno=None, end=None, kind=None):
        rel = rec.get('rel') if rec.get('rel') else rel
        lineno = rec.get('lineno') if rec.get('lineno') else lineno
        end = rec.get('end') if rec.get('end') else end
        key = (rel, lineno, end, rec.get('cls', cls), rec.get('name', name))
        if key in seen_candidates:
            for existing in candidates:
                ekey = (existing.get('rel'), existing.get('lineno'), existing.get('end'),
                        existing.get('cls'), existing.get('name'))
                if ekey == key:
                    if priority > existing.get('priority', 0.0):
                        existing['priority'] = priority
                    if reason not in existing.get('focus_reason', ''):
                        existing['focus_reason'] = existing.get('focus_reason', '') + '+' + reason
                    break
            return
        seen_candidates.add(key)
        if code is None:
            code = _focus_span_code(analysis, rel, lineno, end)
        rec2 = dict(rec)
        rec2['rel'] = rel
        rec2['path'] = rec.get('path') or path or os.path.join(str(analysis.get('root', '/testbed')), rel)
        rec2['cls'] = rec.get('cls') if 'cls' in rec else cls
        rec2['name'] = rec.get('name') or name
        rec2['lineno'] = lineno
        rec2['end'] = end
        rec2['kind'] = rec.get('kind') or kind
        rec2['code'] = code
        rec2['priority'] = priority
        rec2['focus_reason'] = reason
        candidates.append(rec2)

    # 0) Objetivos explicitos por ruta/linea del issue.
    for t in targets:
        if t.get('explicit'):
            add(t, 5000.0, 'explicit')

    # 1) Metodos de clases primarias (incluye __init__ y evidencia fuerte).
    for c in primary:
        methods = []
        for d in defs_by_rel.get(c['rel'], []):
            if d.get('kind') not in ('method', 'func'):
                continue
            if d.get('cls') != c['name']:
                continue
            nlines = d['end'] - d['lineno'] + 1
            if nlines > MAX_FOCUS_LINES:
                continue
            code = _focus_span_code(analysis, c['rel'], d['lineno'], d['end'])
            sev, ev = _focus_evidence(code, weights, raw_tokens)
            nl = d['name'].lower()
            is_init = nl == '__init__'
            name_hit = method_name_hit(d)
            if not (is_init or name_hit or sev >= 7.0):
                continue
            prio = 4000.0
            if is_init:
                prio += 700.0
            if name_hit:
                prio += 650.0
            if d.get('cls') and _strong_name_match(d['cls'], strong_tokens, FOCUS_GENERIC_METHODS):
                prio += 20.0
            prio += min(sev, 400.0) + 0.15 * min(ev, 400.0) - 0.5 * nlines
            methods.append((prio, d, code, sev, ev))
        methods.sort(key=lambda x: (-x[0], x[1]['lineno']))
        for prio, d, code, _sev, _ev in methods[:3]:
            add(d, prio, 'primary_class', code=code, rel=c['rel'],
                path=c.get('path'), cls=d.get('cls'), name=d['name'])

    # 2) __init__ de clases base (herencia) de clases relevantes.
    base_names = []
    base_seen = set()

    def collect_bases(class_name, depth=0):
        if depth > 2:
            return
        for _rel, cdef in class_defs.get(class_name, []):
            for b in cdef.get('bases', []):
                if b and b not in base_seen and b not in ('object',):
                    base_seen.add(b)
                    base_names.append(b)
                    collect_bases(b, depth + 1)

    for c in primary:
        collect_bases(c['name'])

    for bname in base_names:
        for brel, bdef in class_defs.get(bname, []):
            for d in defs_by_rel.get(brel, []):
                if d.get('kind') != 'method' or d.get('cls') != bname or d.get('name') != '__init__':
                    continue
                nlines = d['end'] - d['lineno'] + 1
                if nlines > MAX_FOCUS_LINES:
                    continue
                code = _focus_span_code(analysis, brel, d['lineno'], d['end'])
                sev, ev = _focus_evidence(code, weights, raw_tokens)
                if sev <= 0.0 and not _strong_name_match(bname, strong_tokens, FOCUS_GENERIC_METHODS):
                    continue
                prio = 4050.0 + min(sev, 400.0) + 0.15 * min(ev, 400.0) - 0.35 * nlines
                add(d, prio, 'base_init', code=code, rel=brel,
                    path=bdef.get('path'), cls=d.get('cls'), name=d['name'])

    # 3) Metodos/funciones distintivos (nombre exacto del titulo/token fuerte
    #    o contenido claro en el nombre), evitando nombres genericos.
    for rel, d in all_methods:
        dcls = d.get('cls')
        if dcls in primary_names:
            continue
        nl = d['name'].lower()
        if nl in FOCUS_GENERIC_METHODS or len(nl) < 4:
            continue
        if not method_name_hit(d):
            continue
        nlines = d['end'] - d['lineno'] + 1
        if nlines > MAX_FOCUS_LINES:
            continue
        code = _focus_span_code(analysis, rel, d['lineno'], d['end'])
        sev, ev = _focus_evidence(code, weights, raw_tokens)
        prio = 3350.0 + min(sev, 400.0) + 0.12 * min(ev, 400.0) - 0.6 * nlines
        if nl in title or nl in strong_tokens:
            prio += 450.0
        if dcls:
            cls_l = dcls.lower()
            if cls_l in raw_tokens:
                prio += min(300.0, 80.0 * raw_tokens[cls_l])
            elif _strong_name_match(dcls, strong_tokens, FOCUS_GENERIC_METHODS):
                prio += 160.0
        add(d, prio, 'name_title', code=code, rel=rel, path=d.get('path'),
            cls=dcls, name=d['name'])

    # 4) Clases llamadas/instanciadas desde los mejores candidatos y sus bases.
    top_for_rel = sorted(candidates, key=lambda x: (-x['priority'], x['rel'], x['lineno']))[:6]
    top_rels = {c['rel'] for c in top_for_rel}
    callee_names = []
    callee_seen = set()
    for c in top_for_rel:
        code = c.get('code', '')
        for name in re.findall(r'\b([A-Z][A-Za-z0-9_]*)\s*\(', code):
            if name not in class_defs or name in callee_seen:
                continue
            related = _strong_name_match(name, strong_tokens, FOCUS_GENERIC_METHODS)
            same_file = any(crel in top_rels for crel, _cdef in class_defs.get(name, []))
            if not (related or same_file):
                continue
            callee_seen.add(name)
            callee_names.append((name, related or same_file))
    idx = 0
    while idx < len(callee_names):
        name, related = callee_names[idx]
        idx += 1
        for _rel, cdef in class_defs.get(name, []):
            for b in cdef.get('bases', []):
                if b in class_defs and all(b != x[0] for x in callee_names):
                    callee_names.append((b, related))
    for cname, related in callee_names:
        for crel, cdef in class_defs.get(cname, []):
            rel_methods = []
            for d in defs_by_rel.get(crel, []):
                if d.get('kind') != 'method' or d.get('cls') != cname:
                    continue
                nlines = d['end'] - d['lineno'] + 1
                if nlines > MAX_FOCUS_LINES:
                    continue
                nl = d['name'].lower()
                code = _focus_span_code(analysis, crel, d['lineno'], d['end'])
                sev, ev = _focus_evidence(code, weights, raw_tokens)
                hook = nl in ('__init__', 'doprint', 'emptyprinter') or nl.startswith('_print')
                name_hit = method_name_hit(d)
                allow_hook = hook and (related or sev > 0.0 or name_hit)
                if not (allow_hook or name_hit or sev >= 7.0):
                    continue
                prio = 3520.0 + min(sev, 400.0) + 0.12 * min(ev, 400.0) - 0.5 * nlines
                if nl in ('__init__', 'doprint', 'emptyprinter'):
                    prio += 420.0
                elif nl.startswith('_print'):
                    prio += 120.0
                if name_hit:
                    prio += 450.0
                rel_methods.append((prio, d, code))
            rel_methods.sort(key=lambda x: (-x[0], x[1]['lineno']))
            for prio, d, code in rel_methods[:4]:
                add(d, prio, 'callee_class', code=code, rel=crel,
                    path=cdef.get('path'), cls=d.get('cls'), name=d['name'])

    candidates.sort(key=lambda x: (-x['priority'], x['rel'], x['lineno']))
    return candidates, primary

def class_insertion_targets(analysis, primary):
    """Clases donde insertar un metodo publico definido en el issue."""
    out = []
    seen = set()
    for c in list(primary) + list(analysis.get('classes', [])):
        key = (c['rel'], c['name'], c['lineno'], c['end'])
        if key in seen:
            continue
        seen.add(key)
        if c.get('score', 0.0) <= 0.0:
            continue
        out.append(c)
    return out
