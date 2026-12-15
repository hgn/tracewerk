from datetime import datetime, timedelta

PICKUP_WINDOW = timedelta(hours=2)


# TW:IMPL:0EE2923BB5AEF289
def pickup_deadline(paid_at: datetime) -> datetime:
    return paid_at + PICKUP_WINDOW
