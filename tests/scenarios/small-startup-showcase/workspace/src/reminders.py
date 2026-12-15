from datetime import datetime, timedelta


# Left over from the removed "Send a text message" requirement.
# TW:IMPL:0EE29F930C183E00
def reminder_time(deadline: datetime) -> datetime:
    return deadline - timedelta(hours=1)
