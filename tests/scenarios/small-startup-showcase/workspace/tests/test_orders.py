from src.orders import Order, paid_orders, ready_for_pickup


def test_paid_order_is_ready_TW_VER_0EE29B129ADF18AC():
    assert ready_for_pickup(Order(number=1, paid=True))


def test_unpaid_order_is_not_ready_TW_VER_0EE29B129ADF18AC():
    assert not ready_for_pickup(Order(number=2, paid=False))


def test_collected_order_is_not_ready_again_TW_VER_0EE29B129ADF18AC():
    assert not ready_for_pickup(Order(number=3, paid=True, collected=True))


def test_new_order_starts_unpaid_TW_VER_0EE29B129ADF18AC():
    assert not Order(number=4, paid=False).collected


def test_paid_orders_skip_unpaid_ones_TW_VER_0EE29B129ADF18AC():
    orders = [Order(1, True), Order(2, False), Order(3, True)]
    assert [order.number for order in paid_orders(orders)] == [1, 3]


def test_paid_orders_of_empty_list_TW_VER_0EE29B129ADF18AC():
    assert paid_orders([]) == []


def test_ready_check_ignores_order_number_TW_VER_0EE29B129ADF18AC():
    assert ready_for_pickup(Order(number=999, paid=True))
