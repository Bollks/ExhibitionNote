import { render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { expect, it } from "vitest";
import { UndatedExhibitions } from "./UndatedExhibitions";

it("links every undated Exhibition to its detail page", () => {
  render(
    <MemoryRouter>
      <UndatedExhibitions
        items={[
          { id: "018f89f0-8904-7cc5-b824-2f540120f25f", name: "日期待定展" },
        ]}
      />
    </MemoryRouter>,
  );
  expect(screen.getByRole("link", { name: "日期待定展" })).toHaveAttribute(
    "href",
    "/exhibitions/018f89f0-8904-7cc5-b824-2f540120f25f",
  );
});
