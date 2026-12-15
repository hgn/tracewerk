# Counter workflow

## TW:DEF:0EE29B1CAA7F0B45 Manage prepaid orders at the counter
The counter workflow coordinates paid orders, readiness, deadlines, and labels.
coverage: any
note: Covered only through its children.
TW:REF:0EE29784957072DA

## TW:DEF:0EE295012B70B775 Prepare paid orders for pickup
Staff prepare an order for pickup as soon as payment clears and tell the customer
how long it stays reserved.
coverage: any
TW:REF:0EE29B1CAA7F0B45

## TW:DEF:0EE29B129ADF18AC Mark paid orders ready
An order is ready for staff to prepare for pickup once payment clears.
note: Staff use the readiness check on the counter screen.
TW:REF:0EE295012B70B775

## TW:DEF:0EE2923BB5AEF289 Show a pickup deadline
Give customers two hours from payment to collect an order.
note: The bakery sets aside paid orders for two hours.
TW:REF:0EE295012B70B775

## TW:DEF:0EE2959AD1099232 Show order status to the customer
The customer page shows whether the order is waiting, ready, or collected.
note: Serves both the counter workflow and the customer communication goal.
TW:REF:0EE2960E0F7C88C3
TW:REF:0EE295012B70B775
