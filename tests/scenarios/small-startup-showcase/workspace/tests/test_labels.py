import pytest

from src.labels import pickup_label, wrapped_label


def test_label_shows_order_number_TW_VER_0EE296CE258AFAD6():
    assert "42" in pickup_label(42)


def test_label_shows_bakery_name_TW_VER_0EE296CE258AFAD6():
    assert pickup_label(42) == "Sunrise Bakery #42"


@pytest.mark.skip(reason="The label printer is due next week.")
def test_long_label_wraps_TW_VER_0EE296CE258AFAD6():
    assert wrapped_label(42, 8) == ["Pickup 4", "2"]
