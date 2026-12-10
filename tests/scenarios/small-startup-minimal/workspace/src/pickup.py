from datetime import datetime, timedelta


# TW:IMPL:0EDC0C18B6E2407D
def ready_for_pickup(paid: bool) -> bool:
    return paid


# TW:IMPL:0EDC04B9D2F718AC
def pickup_label(order_number: int) -> str:
    return f"Pickup {order_number}"


# TW:IMPL:0EDC07A3F0C516DE
def pickup_deadline(paid_at: datetime) -> datetime:
    return paid_at + timedelta(hours=2)
