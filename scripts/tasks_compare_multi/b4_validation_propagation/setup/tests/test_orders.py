import pytest

from orders.api import create_order_from_payload
from orders.model import Order
from orders.service import create_order_from_row


def test_valid_order():
    assert Order("a", 2).quantity == 2


def test_model_rejects_non_positive():
    with pytest.raises(ValueError):
        Order("a", 0)
    with pytest.raises(ValueError):
        Order("a", -1)


def test_service_propagates():
    with pytest.raises(ValueError):
        create_order_from_row({"sku": "a", "quantity": 0})


def test_api_propagates():
    with pytest.raises(ValueError):
        create_order_from_payload({"sku": "a", "quantity": -2})
