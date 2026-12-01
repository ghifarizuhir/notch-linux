import { expect, test } from "vitest";
import { formatPrice } from "./models";

test("formats per-token prices per million with two decimals", () => {
  expect(formatPrice("0.0000001")).toBe("$0.10 / 1M");
  expect(formatPrice("0.0000005")).toBe("$0.50 / 1M");
  expect(formatPrice("0.000000003")).toBe("$0.003 / 1M");
});
