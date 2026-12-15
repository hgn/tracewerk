from dataclasses import dataclass


@dataclass
class Order:
    number: int
    paid: bool
    collected: bool = False


# TW:IMPL:0EE29B129ADF18AC
def ready_for_pickup(order: Order) -> bool:
    return order.paid and not order.collected


def paid_orders(orders: list[Order]) -> list[Order]:
    return [order for order in orders if order.paid]
