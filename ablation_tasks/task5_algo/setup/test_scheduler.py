from scheduler import CycleError, UnknownDependency, resolve

import pytest


def test_empty_graph():
    assert resolve({}) == []


def test_single_node():
    assert resolve({"a": []}) == ["a"]


def test_chain():
    assert resolve({"a": ["b"], "b": ["c"], "c": []}) == ["c", "b", "a"]


def test_lexicographic_tiebreak():
    assert resolve({"b": [], "a": []}) == ["a", "b"]


def test_diamond():
    graph = {"a": ["b", "c"], "b": ["d"], "c": ["d"], "d": []}
    assert resolve(graph) == ["d", "b", "c", "a"]


def test_duplicate_dependencies_count_once():
    assert resolve({"a": ["b", "b"], "b": []}) == ["b", "a"]


def test_independent_components_interleave_lexicographically():
    graph = {"z": [], "y": ["z"], "b": [], "a": ["b"]}
    assert resolve(graph) == ["b", "a", "z", "y"]


def test_unknown_dependency():
    with pytest.raises(UnknownDependency):
        resolve({"a": ["z"]})


def test_two_node_cycle():
    with pytest.raises(CycleError):
        resolve({"a": ["b"], "b": ["a"]})


def test_self_cycle():
    with pytest.raises(CycleError):
        resolve({"a": ["a"]})


def test_cycle_detected_with_valid_nodes_present():
    with pytest.raises(CycleError):
        resolve({"a": [], "b": ["c"], "c": ["b"]})
