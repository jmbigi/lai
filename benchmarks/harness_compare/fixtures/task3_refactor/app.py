from pkg.utils import format_name, initials


def greet(first, last):
    return f"Hello {format_name(first, last)}!"


def badge(first, last):
    return f"[{initials(first, last)}]"
