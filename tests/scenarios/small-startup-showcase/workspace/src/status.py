from src.orders import Order, ready_for_pickup


# TW:IMPL:0EE2959AD1099232
def customer_status(order: Order) -> str:
    if order.collected:
        return "collected"
    if ready_for_pickup(order):
        return "ready"
    return "waiting"
