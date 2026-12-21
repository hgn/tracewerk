# Pickup design

TW:ARCH:0EE29B129ADF18AC

The counter screen reads the payment state from the order service. A paid order
appears in the pickup list with its deadline. The label printer uses the order
number shown on the same screen.

## Readiness

The order service is the only place that decides whether an order is ready. The
counter screen and the customer page both ask it and never keep their own copy.

## Missing order notice

TW:ARCH:0EEBBD5014F36CE7

The counter screen puts the order number in the missing order notice so staff
can match the notice to the customer's receipt.
