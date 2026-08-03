export const DEEPSEEK_DATA_NOTICE =
  "当前文字将发送到 DeepSeek 官方 API；图片不会上传。";

export function DeepSeekDataNotice() {
  return <p className="warning">{DEEPSEEK_DATA_NOTICE}</p>;
}
