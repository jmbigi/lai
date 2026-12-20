#!/usr/bin/env python3
"""Potencia y MDE de un diseño pareado (McNemar exacto) — Regla 18.

Responde la pregunta que faltaba en el pre-registro del A/B agéntico n=32:
*¿este n puede detectar el efecto que me importa?* Para un diseño pareado con
`n` pares y `pi` = probabilidad de que un par sea discordante:

- `n_d ≈ n·pi` discordancias esperadas;
- el test exacto bilateral rechaza solo si el reparto se aleja mucho del 50/50;
- el **MDE** es el menor efecto global (pp) detectable con la potencia pedida;
- la **resolution ratio** `q = n / n*` compara el diseño con el n necesario.

Se calcula con la distribución binomial exacta (log-gamma para estabilidad),
no con la aproximación normal: con `n_d ≤ 25` la normal sobreestima la
potencia. Coste O(n_d) por evaluación.

Uso:
    python3 scripts/paired_power.py --n 32 --pi 0.125 --power 0.8
    python3 scripts/paired_power.py --n 32 --pi 0.125 --mde 10
"""

from __future__ import annotations

import argparse
import functools
import math


def log_pmf(n: int, k: int, p: float) -> float:
    if k < 0 or k > n:
        return float("-inf")
    if p <= 0.0:
        return 0.0 if k == 0 else float("-inf")
    if p >= 1.0:
        return 0.0 if k == n else float("-inf")
    return (
        math.lgamma(n + 1)
        - math.lgamma(k + 1)
        - math.lgamma(n - k + 1)
        + k * math.log(p)
        + (n - k) * math.log1p(-p)
    )


def cdf(n: int, k: int, p: float) -> float:
    return min(1.0, sum(math.exp(log_pmf(n, j, p)) for j in range(0, k + 1)))


@functools.lru_cache(maxsize=None)
def reject_threshold(n_d: int, alpha: float = 0.05) -> int | None:
    """Mayor k tal que el McNemar exacto bilateral rechaza con k de n_d discordancias.

    Bajo H0 cada discordancia es un lanzamiento justo; la región de rechazo es
    ``k_obs <= k`` o ``k_obs >= n_d - k`` con ``2 * CDF(k) <= alpha``. Se
    devuelve el **mayor** k que cumple (región de rechazo más amplia), no el
    menor: devolver el menor hacía que `power_at` exigiera que casi todas las
    discordancias fueran a favor y subestimaba la potencia (bug detectado
    2026-12-19 al revisar `n_required`; ver tests/test_paired_power.py).
    """
    if n_d < 2:
        return None
    cumulative = 0.0
    best: int | None = None
    for k in range(0, n_d // 2 + 1):
        cumulative += math.exp(log_pmf(n_d, k, 0.5))
        if min(1.0, 2 * cumulative) <= alpha:
            best = k
        else:
            break
    return best


def power_at(n_d: int, d: int, alpha: float = 0.05) -> float:
    """Potencia si el tratamiento gana d discordancias netas de n_d."""
    if n_d <= 0:
        return 0.0
    k = reject_threshold(n_d, alpha)
    if k is None:
        return 0.0
    p_true = 0.5 + d / (2 * n_d)
    # Rechazo por la cola alta: k_obs >= n_d - k.
    return 1.0 - cdf(n_d, n_d - k - 1, p_true)


def mde(n_pairs: int, fraction_pairs: float, alpha: float = 0.05, power: float = 0.8) -> float | None:
    """Menor efecto global (pp) detectable: d/n_pairs, con n_d = n_pairs·pi."""
    n_d = round(n_pairs * fraction_pairs)
    if n_d < 2:
        return None
    for d_net in range(1, n_d + 1):
        if power_at(n_d, d_net, alpha) >= power:
            return 100.0 * d_net / n_pairs
    return None


def n_required(mde_pp: float, pi: float, alpha: float = 0.05, power: float = 0.8) -> int | None:
    for pairs in range(4, 5001):
        nd = round(pairs * pi)
        if nd < 2:
            continue
        d_net = math.ceil(mde_pp / 100.0 * pairs)
        if d_net <= 0 or d_net > nd:
            continue
        # Cota superior: aunque todas las discordancias fueran a favor, la
        # potencia no puede superar 1; si ni el mejor caso alcanza alpha, no
        # tiene sentido seguir buscando con este pi.
        if reject_threshold(nd, alpha) is None:
            continue
        if power_at(nd, d_net, alpha) >= power:
            return pairs
    return None


def connor_n(delta: float, q: float, alpha: float = 0.05, power: float = 0.8) -> float | None:
    """Tamaño muestral pareado (Connor 1987, Biometrics 43:207-211).

    N = [z_{1-alpha/2}·sqrt(q) + z_{1-beta}·sqrt(q - delta^2)]^2 / delta^2
    donde `q` es la proporción de pares discordantes y `delta` la diferencia
    absoluta esperada. Devuelve None si q <= delta^2 (el efecto no cabe en las
    discordancias esperadas).
    """
    if q <= delta * delta or delta <= 0:
        return None
    z_alpha = normal_quantile(1 - alpha / 2)
    z_beta = normal_quantile(power)
    numerator = (z_alpha * math.sqrt(q) + z_beta * math.sqrt(q - delta * delta)) ** 2
    return numerator / (delta * delta)


def normal_quantile(p: float) -> float:
    """Inversa aproximada de la normal estándar (Acklam), suficiente para potencia."""
    a = [-3.969683028665376e01, 2.209460984245205e02, -2.759285104469687e02,
         1.383577518672690e02, -3.066479806614716e01, 2.506628277459239e00]
    b = [-5.447609879822406e01, 1.615858368580409e02, -1.556989798598866e02,
         6.680131188771972e01, -1.328068155288572e01]
    c = [-7.784894002430293e-03, -3.223964580411365e-01, -2.400758277161838e00,
         -2.549732539343734e00, 4.374664141464968e00, 2.938163982698783e00]
    d = [7.784695709041462e-03, 3.224671290700398e-01, 2.445134137142996e00,
         3.754408661907416e00]
    plow, phigh = 0.02425, 1 - 0.02425
    if p < plow:
        q = math.sqrt(-2 * math.log(p))
        return (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) /                ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1)
    if p > phigh:
        q = math.sqrt(-2 * math.log(1 - p))
        return -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) /                 ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1)
    q = p - 0.5
    r = q * q
    return (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q /            (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--n", type=int, required=True, help="Pares del diseño")
    parser.add_argument("--pi", type=float, required=True, help="Probabilidad de par discordante")
    parser.add_argument("--alpha", type=float, default=0.05)
    parser.add_argument("--power", type=float, default=0.8)
    parser.add_argument("--mde", type=float, default=None, help="MDE objetivo en pp")
    args = parser.parse_args(argv)

    n_d = round(args.n * args.pi)
    print(f"Diseño: n={args.n} pares, pi={args.pi:.3f} -> ~{n_d} discordancias esperadas")
    if n_d < 2:
        print("Menos de 2 discordancias esperadas: el test no puede rechazar nada.")
        return 0

    achievable = mde(args.n, args.pi, args.alpha, args.power)
    if achievable is None:
        print(f"No hay MDE alcanzable con pi={args.pi} y potencia {args.power:.0%}.")
    else:
        print(f"MDE (potencia {args.power:.0%}, alpha {args.alpha}): {achievable:.1f} pp")

    k = reject_threshold(n_d, args.alpha)
    if k is None:
        print(f"Con {n_d} discordancias el test exacto NO puede rechazar a alpha={args.alpha}.")
    else:
        print(f"Rechazo mínimo: {n_d - k}/{n_d} discordancias ({100.0 * (n_d - k) / n_d:.1f} pp)")

    if args.mde is not None:
        required = n_required(args.mde, args.pi, args.alpha, args.power)
        if required is None:
            print(f"No se alcanza un MDE de {args.mde} pp con pi={args.pi} hasta n=5000.")
        else:
            ratio = args.n / required
            verdict = "suficiente" if args.n >= required else "insuficiente"
            print(
                f"n* para MDE {args.mde} pp = {required} pares; "
                f"resolution ratio q = {ratio:.2f} ({verdict})"
            )
    if args.mde is not None:
        delta = args.mde / 100.0
        print("Tabla Connor (delta=%.0f pp, alpha=%.2f, potencia=%.0f%%):" % (
            args.mde, args.alpha, args.power * 100))
        for q_pct in (10, 20, 30, 40):
            n = connor_n(delta, q_pct / 100.0, args.alpha, args.power)
            print(f"  discordancia {q_pct:>2}% -> {('%.0f' % n) if n else 'no alcanzable':>6} pares")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
