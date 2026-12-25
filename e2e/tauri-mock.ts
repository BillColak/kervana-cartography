/**
 * Stands in for the Rust backend when the app runs in a plain browser.
 * Runs inside the page (page.addInitScript), so it can't use anything from outside the function.
 */
export function mockTauri() {
  const node = (
    id: string,
    label: string,
    level: string,
    parentId: string | null,
    x: number,
    y: number,
    more = {},
  ) => ({
    id,
    label,
    level,
    parentId,
    x,
    y,
    color: "#3b82f6",
    markdown: "",
    tags: [],
    painPoints: [],
    audiences: [],
    marketSize: null,
    competition: null,
    validationScore: null,
    fitScore: null,
    collapsed: false,
    researchStatus: "not-started",
    width: 200,
    height: 100,
    createdAt: Date.now(),
    updatedAt: Date.now(),
    ...more,
  });
  const edge = (id: string, sourceId: string, targetId: string) => ({
    id,
    sourceId,
    targetId,
    color: "#3b82f6",
  });

  let nodes = [
    node("root", "Health & Wellness", "core-market", null, 0, 200, {
      researchStatus: "complete",
      competition: "high",
    }),
    node("fitness", "Fitness & Exercise", "submarket", "root", 340, 100, {
      markdown: "## Fitness\n\nHome workouts. See [[Nutrition & Diet]].",
      painPoints: ["Expensive gym memberships"],
      audiences: ["Adults 20-40"],
      competition: "medium",
      validationScore: 65,
    }),
    node("nutrition", "Nutrition & Diet", "submarket", "root", 340, 300, {
      markdown: "Fact.\n\n<details>Source</details>",
    }),
    node("sleep", "Sleep Optimization", "niche", "fitness", 680, 100),
  ];
  let edges = [
    edge("e1", "root", "fitness"),
    edge("e2", "root", "nutrition"),
    edge("e3", "fitness", "sleep"),
  ];
  let founder: unknown = null;
  // biome-ignore lint/suspicious/noExplicitAny: loose on purpose, this is a stand-in
  const results: Record<string, any[]> = {};
  // biome-ignore lint/suspicious/noExplicitAny: same
  const steps: Record<string, any[]> = {};
  let count = 0;

  const evaluation = (id: string) => {
    const list = results[id] ?? [];
    const fitScore = list.length
      ? Math.round(list.reduce((sum, r) => sum + r.score, 0) / list.length)
      : null;
    nodes = nodes.map((n) => (n.id === id ? { ...n, fitScore } : n));
    return {
      results: list,
      fitScore,
      fitBasis: list.length,
      acceptedSteps: (steps[id] ?? []).filter((s) => s.accepted).length,
    };
  };
  const forces = ["Rivalry", "New entrants", "Substitutes", "Buyer power", "Supplier power"];
  const store = (id: string, framework: string, data: unknown, score: number, model: string) => {
    results[id] = [
      ...(results[id] ?? []).filter((r) => r.framework !== framework),
      { framework, data, score, model, updatedAt: Date.now() },
    ];
    return evaluation(id);
  };

  // biome-ignore lint/suspicious/noExplicitAny: same
  const commands: Record<string, (args: any) => unknown> = {
    get_all_nodes: () => nodes,
    get_edges: () => edges,
    create_node: ({ input }) => {
      const made = node(
        `node_${++count}`,
        input.label,
        input.level,
        input.parentId ?? null,
        input.x,
        input.y,
        {
          color: input.color,
        },
      );
      nodes = [...nodes, made];
      return made;
    },
    update_node: ({ id, input }) => {
      nodes = nodes.map((n) => (n.id === id ? { ...n, ...input } : n));
      return nodes.find((n) => n.id === id);
    },
    delete_node: ({ id }) => {
      const gone = new Set([id]);
      for (const _ of nodes)
        for (const n of nodes) if (n.parentId && gone.has(n.parentId)) gone.add(n.id);
      nodes = nodes.filter((n) => !gone.has(n.id));
      edges = edges.filter((e) => !gone.has(e.sourceId) && !gone.has(e.targetId));
      return null;
    },
    create_edge: ({ sourceId, targetId }) => {
      const made = edge(`edge_${++count}`, sourceId, targetId);
      edges = [...edges.filter((e) => e.targetId !== targetId), made];
      return made;
    },
    search_nodes: ({ query }) =>
      nodes.filter((n) => n.label.toLowerCase().includes(query.toLowerCase())),
    get_ai_provider: () => ({ provider: "mock", available: true }),
    get_embedding_status: () => ({
      embeddedNodes: 4,
      totalNodes: 4,
      coverage: 100,
      providerAvailable: true,
    }),
    embed_node: () => true,
    embed_all_nodes: () => ({ total: 4, embedded: 4, skipped: 0, errors: 0, lastError: null }),
    find_similar_nodes: () => [],
    get_research_results: () => [],
    get_evaluation: ({ nodeId }) => evaluation(nodeId),
    run_framework: ({ nodeId, framework }) => {
      if (framework !== "porters-5")
        throw "The AI gave an answer that could not be read. Try again.";
      const data = {
        forces: forces.map((name) => ({ name, score: 5, reason: "Because." })),
        summary: "An even fight.",
      };
      return store(nodeId, framework, data, 50, "mock-model");
    },
    save_framework: ({ nodeId, framework, data }) => store(nodeId, framework, data, 60, "edited"),
    get_founder_profile: () => founder,
    save_founder_profile: ({ profile }) => {
      founder = profile;
      return null;
    },
    get_steps: ({ nodeId }) => steps[nodeId] ?? [],
    save_step: ({ nodeId, ...step }) => {
      steps[nodeId] = [
        ...(steps[nodeId] ?? []).filter((s) => s.step !== step.step),
        { ...step, updatedAt: Date.now() },
      ];
      return evaluation(nodeId);
    },
    draft_step: ({ step }) => `Drafted text for step ${step}.`,
  };

  Object.assign(window, {
    __TAURI_INTERNALS__: {
      invoke: async (cmd: string, args = {}) => {
        if (!commands[cmd]) throw `Not in the mock: ${cmd}`;
        // Copies, like the real bridge: the page must not be able to change the "database" directly.
        return structuredClone(commands[cmd](args));
      },
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
    },
  });
}
