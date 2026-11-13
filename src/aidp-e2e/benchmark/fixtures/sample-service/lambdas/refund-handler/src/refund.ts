export interface RefundRequest {
  orderId: string;
  amount: number;
  reason?: string;
}

export async function processRefund(req: RefundRequest): Promise<void> {
  // Scenario hint: missing idempotency check (audit will catch).
  console.log(`refund processed: ${req.orderId} amount=${req.amount}`);
}
