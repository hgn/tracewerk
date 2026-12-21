from src.counter import missing_order_notice, print_receipt


def test_prepaid_receipt_TW_VER_0EEBB73723D936DE(capsys):
    print_receipt(42)
    assert capsys.readouterr().out == "Paid in full: order #42\n"


def test_notice_identifies_missing_order_TW_VER_0EEBBD5014F36CE7():
    assert missing_order_notice(73) == "Order #73 is missing from the pickup shelf."
