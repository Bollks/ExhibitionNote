import {
  analyzeExhibitionTextResponseSchema,
  deepSeekConnectionStatusSchema,
  type DeepSeekConnectionStatus,
} from "../../../shared/contracts/deepseek";
import { invokeCommand } from "../../../shared/lib/invoke";
import { exhibitionCandidateSchema } from "../model/candidate";

export async function analyzeExhibitionText(text: string) {
  const response = await invokeCommand(
    "analyze_exhibition_text",
    { request: { text } },
    analyzeExhibitionTextResponseSchema,
  );
  const candidate = exhibitionCandidateSchema.safeParse(response.candidate);
  if (!candidate.success) {
    throw {
      code: "invalid_model_output",
      message: "DeepSeek 返回的信息格式无效。",
      retryable: false,
      requestId: response.requestId,
    };
  }
  return { ...response, candidate: candidate.data };
}

export function testDeepSeekConnection(): Promise<DeepSeekConnectionStatus> {
  return invokeCommand(
    "test_deepseek_connection",
    undefined,
    deepSeekConnectionStatusSchema,
  );
}
