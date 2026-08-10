import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, it } from "vitest";
import { OcrReviewPanel } from "./OcrReviewPanel";

it("shows low-confidence lines and lets the user correct combined text", async () => {
  const user = userEvent.setup();
  function Harness() {
    const [text, setText] = useState("原识别文字");
    return (
      <OcrReviewPanel
        onTextChange={setText}
        text={text}
        result={{
          text: "原识别文字",
          lines: [
            {
              text: "原识别文字",
              score: 0.6,
              polygon: [],
              lowConfidence: true,
            },
          ],
          metrics: { detMs: 1, recMs: 2, totalMs: 3 },
        }}
      />
    );
  }
  render(<Harness />);
  expect(screen.getByText("低置信度")).toBeVisible();
  await user.clear(screen.getByLabelText("OCR 文字"));
  await user.type(screen.getByLabelText("OCR 文字"), "修正文字");
  expect(screen.getByLabelText("OCR 文字")).toHaveValue("修正文字");
});
