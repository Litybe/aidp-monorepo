import { processRefund } from "../src/refund";

test("processes a refund without throwing", async () => {
  await expect(processRefund({ orderId: "o1", amount: 10 })).resolves.toBeUndefined();
});
