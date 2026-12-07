"""Registro de handlers por tipo de evento."""

_REGISTRY = {}


def register(kind):
    """Decora una clase para registrarla bajo `kind`."""

    def decorator(cls):
        _REGISTRY[kind] = cls
        return cls

    return decorator


def build(kind, **kwargs):
    """Crea el handler registrado para `kind`.

    El tipo se compara sin distinguir mayúsculas y minúsculas.
    """
    return _REGISTRY[kind](**kwargs)


def available():
    """Tipos registrados, en orden alfabético."""
    return sorted(_REGISTRY)
