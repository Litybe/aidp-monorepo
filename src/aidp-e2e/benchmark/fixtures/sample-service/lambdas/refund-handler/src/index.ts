import { SNSEvent, SNSHandler } from "aws-lambda";
import { processRefund } from "./refund";

export const handler: SNSHandler = async (event: SNSEvent) => {
  for (const record of event.Records) {
    const msg = JSON.parse(record.Sns.Message);
    await processRefund(msg);
  }
};
