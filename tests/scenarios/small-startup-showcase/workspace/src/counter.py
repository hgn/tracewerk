# TW:IMPL:0EEBB73723D936DE
def print_receipt(order_number: int) -> None:
    print(f"Paid in full: order #{order_number}")


# TW:IMPL:0EEBBD5014F36CE7
def missing_order_notice(order_number: int) -> str:
    return f"Order #{order_number} is missing from the pickup shelf."
