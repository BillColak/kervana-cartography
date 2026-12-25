import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { getResearchResults, startResearch } from "../research";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

describe("research actions", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("startResearch passes nodeId and jobType", async () => {
    const job = { id: "job_1", nodeId: "a", jobType: "EXPAND", status: "QUEUED" };
    mockInvoke.mockResolvedValueOnce(job);

    const result = await startResearch("a", "EXPAND");
    expect(mockInvoke).toHaveBeenCalledWith("start_research", {
      nodeId: "a",
      jobType: "EXPAND",
    });
    expect(result).toEqual(job);
  });

  it("getResearchResults passes nodeId", async () => {
    mockInvoke.mockResolvedValueOnce([]);

    const result = await getResearchResults("a");
    expect(mockInvoke).toHaveBeenCalledWith("get_research_results", { nodeId: "a" });
    expect(result).toEqual([]);
  });
});
