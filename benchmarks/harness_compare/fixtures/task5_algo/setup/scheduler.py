"""Planificador de tareas con dependencias."""


class CycleError(Exception):
    """El grafo de dependencias contiene un ciclo."""


class UnknownDependency(Exception):
    """Una dependencia no existe como nodo del grafo."""


def resolve(graph):
    """Devuelve el orden de ejecución de los nodos de `graph`.

    `graph` es un dict `nodo -> lista de dependencias`.

    Reglas:
      * un nodo solo puede aparecer después de todas sus dependencias;
      * entre los nodos listos a la vez se elige el menor en orden
        lexicográfico (comparación de cadenas de Python);
      * las dependencias repetidas en una lista cuentan una sola vez;
      * si una dependencia no es una clave del grafo se lanza
        `UnknownDependency`;
      * si hay un ciclo se lanza `CycleError`.
    """
    raise NotImplementedError("resolve not implemented")
