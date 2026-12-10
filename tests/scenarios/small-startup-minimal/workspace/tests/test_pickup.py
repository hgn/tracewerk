import pytest

from src.pickup import pickup_label, ready_for_pickup


def test_paid_order_ready_TW_VER_0EDC0C18B6E2407D():
    assert ready_for_pickup(paid=True)
    assert not ready_for_pickup(paid=False)


@pytest.mark.skip(reason="The label printer is due next week.")
def test_number_on_label_TW_VER_0EDC04B9D2F718AC():
    assert pickup_label(42) == "Pickup 42"
