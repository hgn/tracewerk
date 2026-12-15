BAKERY_NAME = "Sunrise Bakery"


# TW:IMPL:0EE296CE258AFAD6
def pickup_label(order_number: int) -> str:
    return f"Pickup {order_number}"


def wrapped_label(order_number: int, width: int) -> list[str]:
    text = pickup_label(order_number)
    return [text[start:start + width] for start in range(0, len(text), width)]
