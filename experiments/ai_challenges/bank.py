"""Banco de desafíos de IA para modelos locales (Regla Primera, REQ-062).

Cada tarea trae un archivo inicial con un stub y un `check` oculto que debe
fallar con el stub y pasar con la solución de referencia. El banco se escribe a
JSON para el arnés (`agentic_ab.py`) y se usa como semilla del dataset de
entrenamiento (`experiments/ai_knowledge/`).

Cubre: redes neuronales (linear, MLP, ReLU), optimización (SGD, cross-entropy),
capas (max-pool, layer-norm) y arquitecturas (atención escalada).
"""

from __future__ import annotations

import json
from pathlib import Path

TASKS = [
    {
        "id": "ai_linear_forward",
        "kind": "capa_red_neuronal",
        "split": "train",
        "files": {"linear.py": "def linear_forward(x, w, b):\n    return None\n"},
        "task": (
            "Implementa linear_forward(x, w, b) en linear.py: devuelve la lista "
            "y_i = b[i] + suma_j w[i][j] * x[j]. Sin numpy."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from linear import linear_forward as f\n"
            "assert f([1, 2], [[1, 0], [0, 1], [1, 1]], [0, 1, 0]) == [1, 3, 3]\n"
            "assert f([0, 0], [[2, -1]], [5]) == [5]\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "def linear_forward(x, w, b):\n"
            "    return [\n"
            "        float(b[i] + sum(w[i][j] * x[j] for j in range(len(x))))\n"
            "        for i in range(len(w))\n"
            "    ]\n"
        ),
    },
    {
        "id": "ai_relu_backward",
        "kind": "red_neuronal",
        "split": "train",
        "files": {"relu.py": "def relu_backward(dout, x):\n    return None\n"},
        "task": (
            "Implementa relu_backward(dout, x) en relu.py: el gradiente de ReLU "
            "respecto de la entrada; devuelve dout[i] si x[i] > 0, si no 0.0."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from relu import relu_backward as f\n"
            "assert f([1.0, -2.0, 3.0], [-1.0, 0.0, 2.0]) == [0.0, 0.0, 3.0]\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "def relu_backward(dout, x):\n"
            "    return [d if value > 0 else 0.0 for d, value in zip(dout, x)]\n"
        ),
    },
    {
        "id": "ai_softmax",
        "kind": "optimizacion",
        "split": "train",
        "files": {"softmax.py": "def softmax(logits):\n    return None\n"},
        "task": (
            "Implementa softmax(logits) en softmax.py de forma numéricamente "
            "estable (resta el máximo antes de exponenciar). Devuelve lista de "
            "probabilidades que suman 1."
        ),
        "check": (
            "import math, sys\n"
            "sys.path.insert(0, '.')\n"
            "from softmax import softmax as f\n"
            "p = f([0.0, 0.0])\n"
            "assert all(abs(a - 0.5) < 1e-9 for a in p), p\n"
            "q = f([1000.0, 1001.0])\n"
            "assert abs(sum(q) - 1.0) < 1e-9, q\n"
            "assert abs(q[1] / q[0] - math.e) < 1e-6, q\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "import math\n"
            "\n"
            "def softmax(logits):\n"
            "    top = max(logits)\n"
            "    exps = [math.exp(value - top) for value in logits]\n"
            "    total = sum(exps)\n"
            "    return [value / total for value in exps]\n"
        ),
    },
    {
        "id": "ai_cross_entropy",
        "kind": "optimizacion",
        "split": "train",
        "files": {
            "loss.py": "def cross_entropy(logits, label):\n    return None\n"
        },
        "task": (
            "Implementa cross_entropy(logits, label) en loss.py: pérdida "
            "softmax + entropía cruzada para el índice `label`, estable "
            "numéricamente. Sin numpy."
        ),
        "check": (
            "import math, sys\n"
            "sys.path.insert(0, '.')\n"
            "from loss import cross_entropy as f\n"
            "got = f([1.0, 2.0, 3.0], 2)\n"
            "want = math.log(sum(math.exp(v) for v in [1.0, 2.0, 3.0])) - 3.0\n"
            "assert abs(got - want) < 1e-9, (got, want)\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "import math\n"
            "\n"
            "def cross_entropy(logits, label):\n"
            "    top = max(logits)\n"
            "    lse = top + math.log(sum(math.exp(v - top) for v in logits))\n"
            "    return lse - logits[label]\n"
        ),
    },
    {
        "id": "ai_sgd_step",
        "kind": "optimizacion",
        "split": "train",
        "files": {"sgd.py": "def sgd_step(params, grads, lr):\n    return None\n"},
        "task": (
            "Implementa sgd_step(params, grads, lr) en sgd.py: descenso de "
            "gradiente, devuelve la lista params[i] - lr * grads[i]. Sin numpy."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from sgd import sgd_step as f\n"
            "assert f([1.0, -2.0], [0.5, 0.25], 0.1) == [0.95, -2.025]\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "def sgd_step(params, grads, lr):\n"
            "    return [p - lr * g for p, g in zip(params, grads)]\n"
        ),
    },
    {
        "id": "ai_mlp_forward",
        "kind": "arquitectura",
        "split": "train",
        "files": {
            "mlp.py": "def mlp_forward(x, w1, b1, w2, b2):\n    return None\n"
        },
        "task": (
            "Implementa mlp_forward(x, w1, b1, w2, b2) en mlp.py para una red "
            "de 2 capas con ReLU en la oculta y salida lineal. Sin numpy."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from mlp import mlp_forward as f\n"
            "got = f([1.0, -1.0], [[1.0, 1.0], [1.0, -1.0]], [0.0, 0.0], "
            "[[1.0, -1.0]], [0.0])\n"
            "assert got == [-2.0], got\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "def mlp_forward(x, w1, b1, w2, b2):\n"
            "    hidden = [\n"
            "        max(0.0, b1[i] + sum(w1[i][j] * x[j] for j in range(len(x))))\n"
            "        for i in range(len(w1))\n"
            "    ]\n"
            "    return [\n"
            "        b2[i] + sum(w2[i][j] * hidden[j] for j in range(len(hidden)))\n"
            "        for i in range(len(w2))\n"
            "    ]\n"
        ),
    },
    {
        "id": "ai_maxpool2d",
        "kind": "capa",
        "split": "test",
        "files": {"pool.py": "def maxpool2d(matrix):\n    return None\n"},
        "task": (
            "Implementa maxpool2d(matrix) en pool.py: max-pooling 2x2 con "
            "stride 2 sobre una matriz cuadrada de tamaño par. Devuelve la "
            "matriz reducida. Sin numpy."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from pool import maxpool2d as f\n"
            "m = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 16]]\n"
            "assert f(m) == [[6, 8], [14, 16]]\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "def maxpool2d(matrix):\n"
            "    out = []\n"
            "    for i in range(0, len(matrix), 2):\n"
            "        row = []\n"
            "        for j in range(0, len(matrix[0]), 2):\n"
            "            row.append(max(\n"
            "                matrix[i][j], matrix[i + 1][j],\n"
            "                matrix[i][j + 1], matrix[i + 1][j + 1],\n"
            "            ))\n"
            "        out.append(row)\n"
            "    return out\n"
        ),
    },
    {
        "id": "ai_layernorm",
        "kind": "capa",
        "split": "test",
        "files": {"norm.py": "def layernorm(x, eps=1e-5):\n    return None\n"},
        "task": (
            "Implementa layernorm(x, eps=1e-5) en norm.py: normaliza el vector "
            "por su media y desviación típica poblacional, con eps. x es una "
            "lista de floats (no un tensor). Fórmula: mean = sum(x)/len(x); "
            "var = sum((xi-mean)**2)/len(x); salida_i = (xi-mean)/"
            "sqrt(var+eps). Python estándar, sin numpy/torch."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from norm import layernorm as f\n"
            "got = f([1.0, 2.0, 3.0, 4.0])\n"
            "mean = sum(got) / len(got)\n"
            "var = sum((v - mean) ** 2 for v in got) / len(got)\n"
            "assert abs(mean) < 1e-6, mean\n"
            "assert abs(var - 1.0) < 1e-4, var\n"
            "assert abs(got[0] + 1.341641) < 1e-4, got\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "import math\n"
            "\n"
            "def layernorm(x, eps=1e-5):\n"
            "    mean = sum(x) / len(x)\n"
            "    var = sum((v - mean) ** 2 for v in x) / len(x)\n"
            "    denom = math.sqrt(var + eps)\n"
            "    return [(v - mean) / denom for v in x]\n"
        ),
    },
    {
        "id": "ai_attention_score",
        "kind": "arquitectura",
        "split": "test",
        "files": {"attn.py": "def attention_score(q, k):\n    return None\n"},
        "task": (
            "Implementa attention_score(q, k) en attn.py: producto escalar "
            "q·k dividido por sqrt(len(q)) (scaled dot-product, un escalar). "
            "Sin numpy."
        ),
        "check": (
            "import math, sys\n"
            "sys.path.insert(0, '.')\n"
            "from attn import attention_score as f\n"
            "got = f([1.0, 0.0], [1.0, 1.0])\n"
            "assert abs(got - 1.0 / math.sqrt(2.0)) < 1e-9, got\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "import math\n"
            "\n"
            "def attention_score(q, k):\n"
            "    return sum(a * b for a, b in zip(q, k)) / math.sqrt(len(q))\n"
        ),
    },
    {
        "id": "ai_adam_update",
        "kind": "optimizacion",
        "split": "train",
        "files": {
            "adam.py": (
                "def adam_update(param, grad, m, v, t, lr=0.001, "
                "beta1=0.9, beta2=0.999, eps=1e-8):\n    return None\n"
            )
        },
        "task": (
            "Implementa adam_update(param, grad, m, v, t, ...) en adam.py: un "
            "paso de Adam. Devuelve (param_nuevo, m_nuevo, v_nuevo). "
            "m = beta1*m + (1-beta1)*grad; v = beta2*v + (1-beta2)*grad**2; "
            "corrige sesgo con 1-beta**t. Python estándar."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from adam import adam_update as f\n"
            "p, m, v = f(1.0, 0.1, 0.0, 0.0, 1)\n"
            "assert abs(p - 0.999) < 1e-9, p\n"
            "assert abs(m - 0.01) < 1e-12, m\n"
            "assert abs(v - 1e-5) < 1e-15, v\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "import math\n"
            "\n"
            "def adam_update(param, grad, m, v, t, lr=0.001, beta1=0.9, "
            "beta2=0.999, eps=1e-8):\n"
            "    m = beta1 * m + (1 - beta1) * grad\n"
            "    v = beta2 * v + (1 - beta2) * grad * grad\n"
            "    m_hat = m / (1 - beta1 ** t)\n"
            "    v_hat = v / (1 - beta2 ** t)\n"
            "    param = param - lr * m_hat / (math.sqrt(v_hat) + eps)\n"
            "    return param, m, v\n"
        ),
    },
    {
        "id": "ai_sgd_momentum",
        "kind": "optimizacion",
        "split": "train",
        "files": {
            "momentum.py": (
                "def sgd_momentum(param, grad, velocity, lr=0.1, "
                "momentum=0.9):\n    return None\n"
            )
        },
        "task": (
            "Implementa sgd_momentum(param, grad, velocity, lr, momentum) en "
            "momentum.py: velocity = momentum*velocity + grad; "
            "param = param - lr*velocity. Devuelve (param, velocity)."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from momentum import sgd_momentum as f\n"
            "p, v = f(1.0, 0.5, 0.0)\n"
            "assert abs(v - 0.5) < 1e-12, v\n"
            "assert abs(p - 0.95) < 1e-12, p\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "def sgd_momentum(param, grad, velocity, lr=0.1, momentum=0.9):\n"
            "    velocity = momentum * velocity + grad\n"
            "    param = param - lr * velocity\n"
            "    return param, velocity\n"
        ),
    },
    {
        "id": "ai_cross_entropy_grad",
        "kind": "optimizacion",
        "split": "train",
        "files": {
            "ce_grad.py": (
                "def cross_entropy_grad(logits, label):\n    return None\n"
            )
        },
        "task": (
            "Implementa cross_entropy_grad(logits, label) en ce_grad.py: "
            "gradiente de la entropía cruzada softmax respecto de los logits, "
            "es decir softmax(logits) con 1 restado en la posición label. "
            "Devuelve una lista."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from ce_grad import cross_entropy_grad as f\n"
            "g = f([1.0, 2.0, 3.0], 2)\n"
            "assert len(g) == 3\n"
            "assert abs(sum(g)) < 1e-9, g\n"
            "assert g[2] < 0 and g[0] > 0 and g[1] > 0, g\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "import math\n"
            "\n"
            "def cross_entropy_grad(logits, label):\n"
            "    top = max(logits)\n"
            "    exps = [math.exp(v - top) for v in logits]\n"
            "    total = sum(exps)\n"
            "    probs = [v / total for v in exps]\n"
            "    probs[label] -= 1.0\n"
            "    return probs\n"
        ),
    },
    {
        "id": "ai_linear_backward",
        "kind": "red_neuronal",
        "split": "test",
        "files": {
            "linear_bw.py": (
                "def linear_backward(dout, x, w):\n    return None\n"
            )
        },
        "task": (
            "Implementa linear_backward(dout, x, w) en linear_bw.py para "
            "y = w·x: devuelve (dx, dw, db) con dx_j = sum_i w[i][j]*dout[i], "
            "dw[i][j] = dout[i]*x[j], db = dout. Python estándar."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from linear_bw import linear_backward as f\n"
            "dx, dw, db = f([1.0, 2.0], [3.0, 4.0], [[1.0, 0.0], [0.0, 1.0]])\n"
            "assert dx == [1.0, 2.0], dx\n"
            "assert dw == [[3.0, 4.0], [6.0, 8.0]], dw\n"
            "assert db == [1.0, 2.0], db\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "def linear_backward(dout, x, w):\n"
            "    out, inp = len(dout), len(x)\n"
            "    dx = [sum(w[i][j] * dout[i] for i in range(out)) for j in range(inp)]\n"
            "    dw = [[dout[i] * x[j] for j in range(inp)] for i in range(out)]\n"
            "    return dx, dw, list(dout)\n"
        ),
    },
    {
        "id": "ai_attention_softmax",
        "kind": "arquitectura",
        "split": "test",
        "files": {
            "attn_softmax.py": (
                "def attention_softmax(q, keys, values):\n    return None\n"
            )
        },
        "task": (
            "Implementa attention_softmax(q, keys, values) en "
            "attn_softmax.py: scores_i = (q·keys_i)/sqrt(len(q)); aplica "
            "softmax a los scores y devuelve la suma ponderada de values "
            "(cada value es una lista). Python estándar."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from attn_softmax import attention_softmax as f\n"
            "got = f([1.0, 0.0], [[1.0, 0.0], [1.0, 0.0]], [[10.0], [20.0]])\n"
            "assert abs(got[0] - 15.0) < 1e-9, got\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "import math\n"
            "\n"
            "def attention_softmax(q, keys, values):\n"
            "    scores = [sum(a * b for a, b in zip(q, k)) / math.sqrt(len(q)) for k in keys]\n"
            "    top = max(scores)\n"
            "    exps = [math.exp(s - top) for s in scores]\n"
            "    total = sum(exps)\n"
            "    weights = [e / total for e in exps]\n"
            "    width = len(values[0])\n"
            "    return [sum(weights[i] * values[i][j] for i in range(len(values))) for j in range(width)]\n"
        ),
    },
    {
        "id": "ai_batchnorm",
        "kind": "capa",
        "split": "test",
        "files": {"bn.py": "def batchnorm(x, eps=1e-5):\n    return None\n"},
        "task": (
            "Implementa batchnorm(x, eps=1e-5) en bn.py: x es una lista de "
            "filas (batch × features); normaliza cada feature por media y "
            "varianza poblacional sobre el batch, con eps. Devuelve lista de "
            "listas. Python estándar."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from bn import batchnorm as f\n"
            "got = f([[1, 2], [3, 4]])\n"
            "assert all(abs(v + 1.0) < 1e-4 for v in got[0]), got\n"
            "assert all(abs(v - 1.0) < 1e-4 for v in got[1]), got\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "def batchnorm(x, eps=1e-5):\n"
            "    n, d = len(x), len(x[0])\n"
            "    mean = [sum(row[j] for row in x) / n for j in range(d)]\n"
            "    var = [sum((row[j] - mean[j]) ** 2 for row in x) / n for j in range(d)]\n"
            "    return [\n"
            "        [(row[j] - mean[j]) / ((var[j] + eps) ** 0.5) for j in range(d)]\n"
            "        for row in x\n"
            "    ]\n"
        ),
    },
    {
        "id": "ai_attention_mask",
        "kind": "arquitectura",
        "split": "test",
        "files": {"attn_mask.py": "def attention_masked(scores, mask):\n    return None\n"},
        "task": (
            "Implementa attention_masked(scores, mask) en attn_mask.py: aplica "
            "softmax solo a las posiciones con mask=True (las demás peso 0). "
            "Devuelve la lista de pesos. Python estándar."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from attn_mask import attention_masked as f\n"
            "w = f([1.0, 2.0, 3.0], [True, False, True])\n"
            "assert abs(w[1]) < 1e-12, w\n"
            "assert abs(sum(w) - 1.0) < 1e-9, w\n"
            "assert w[2] > w[0], w\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "import math\n"
            "\n"
            "def attention_masked(scores, mask):\n"
            "    kept = [s for s, keep in zip(scores, mask) if keep]\n"
            "    top = max(kept)\n"
            "    exps = [math.exp(s - top) if keep else 0.0 for s, keep in zip(scores, mask)]\n"
            "    total = sum(exps)\n"
            "    return [e / total for e in exps]\n"
        ),
    },
    {
        "id": "ai_conv2d_stride2",
        "kind": "capa",
        "split": "test",
        "files": {"conv_s2.py": "def conv2d_stride2(x, kernel):\n    return None\n"},
        "task": (
            "Implementa conv2d_stride2(x, kernel) en conv_s2.py: convolución "
            "2D válida con stride 2 y kernel 2×2; devuelve lista de listas. "
            "Python estándar."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from conv_s2 import conv2d_stride2 as f\n"
            "x = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 16]]\n"
            "k = [[1, 0], [0, 1]]\n"
            "assert f(x, k) == [[7, 11], [23, 27]], f(x, k)\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "def conv2d_stride2(x, kernel):\n"
            "    kh, kw = len(kernel), len(kernel[0])\n"
            "    out = []\n"
            "    for i in range(0, len(x) - kh + 1, 2):\n"
            "        row = []\n"
            "        for j in range(0, len(x[0]) - kw + 1, 2):\n"
            "            total = sum(\n"
            "                x[i + di][j + dj] * kernel[di][dj]\n"
            "                for di in range(kh) for dj in range(kw)\n"
            "            )\n"
            "            row.append(total)\n"
            "        out.append(row)\n"
            "    return out\n"
        ),
    },
    {
        "id": "ai_conv2d_valid",
        "kind": "capa",
        "split": "test",
        "files": {
            "conv.py": "def conv2d_valid(x, kernel):\n    return None\n"
        },
        "task": (
            "Implementa conv2d_valid(x, kernel) en conv.py: convolución 2D "
            "válida (sin padding, stride 1) de una matriz x con un kernel "
            "cuadrado; devuelve una matriz de listas. Python estándar."
        ),
        "check": (
            "import sys\n"
            "sys.path.insert(0, '.')\n"
            "from conv import conv2d_valid as f\n"
            "x = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]\n"
            "k = [[1, 0], [0, -1]]\n"
            "assert f(x, k) == [[-4, -4], [-4, -4]]\n"
            "print('HIDDEN_OK')\n"
        ),
        "reference": (
            "def conv2d_valid(x, kernel):\n"
            "    kh, kw = len(kernel), len(kernel[0])\n"
            "    out = []\n"
            "    for i in range(len(x) - kh + 1):\n"
            "        row = []\n"
            "        for j in range(len(x[0]) - kw + 1):\n"
            "            total = 0\n"
            "            for di in range(kh):\n"
            "                for dj in range(kw):\n"
            "                    total += x[i + di][j + dj] * kernel[di][dj]\n"
            "            row.append(total)\n"
            "        out.append(row)\n"
            "    return out\n"
        ),
    },
]


def bank() -> dict:
    return {
        "schema": "lai.ai_challenges.v1",
        "created_at": "2026-12-23",
        "role": "desafios de IA para modelos locales (Regla Primera, REQ-062)",
        "count": len(TASKS),
        "splits": {
            "train": [t["id"] for t in TASKS if t["split"] == "train"],
            "test": [t["id"] for t in TASKS if t["split"] == "test"],
        },
        "tasks": TASKS,
    }


def write_bank(path: Path) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(bank(), indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    return path


if __name__ == "__main__":
    out = Path(__file__).resolve().parent / "ai_challenges_v1.json"
    write_bank(out)
    print(out)
