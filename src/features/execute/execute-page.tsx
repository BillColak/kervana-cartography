import { type StepResult, draftStep, getSteps, saveStep } from "@/actions/evaluate";
import { Button } from "@/components/ui/button";
import steps from "@/data/steps.json";
import { PlateEditor } from "@/features/editor/plate-editor";
import { useErrorStore } from "@/lib/error-store";
import { useEvaluateStore } from "@/lib/evaluate-store";
import { useStore } from "@/lib/store";
import { pathTo } from "@/lib/tree";
import { cn } from "@/lib/utils";
import type { MarketNodeData } from "@/types/market";
import { Check, Circle, CircleDot, Loader2, Sparkles } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { changedSince } from "./changed-since";

export function ExecutePage() {
  const node = useStore((s) => s.nodes.find((n) => n.id === s.selectedNodeId));
  if (!node) {
    return (
      <div className="flex-1 flex items-center justify-center p-8 text-center text-muted-foreground">
        Pick a niche in the sidebar to plan it in 24 steps.
      </div>
    );
  }
  return <Plan key={node.id} node={node} />;
}

type Steps = Map<number, StepResult>;
const emptyStep = (step: number): StepResult => ({
  step,
  notes: "",
  content: "",
  accepted: false,
  updatedAt: 0,
});

function Plan({ node }: { node: MarketNodeData }) {
  const nodes = useStore((s) => s.nodes);
  const setEvaluation = useEvaluateStore((s) => s.setEvaluation);
  const pushError = useErrorStore((s) => s.pushError);
  const [saved, setSaved] = useState<Steps | null>(null);
  const [current, setCurrent] = useState(1);
  const savedRef = useRef(saved);
  savedRef.current = saved;

  useEffect(() => {
    let live = true;
    getSteps(node.id)
      .then((list) => {
        if (!live) return;
        setSaved(new Map(list.map((s) => [s.step, s])));
        // Carry on at the first step that isn't settled.
        setCurrent(
          steps.find((d) => !list.some((s) => s.step === d.step && s.accepted))?.step ?? 1,
        );
      })
      .catch((err) => pushError(String(err), "load the plan"));
    return () => {
      live = false;
    };
  }, [node.id, pushError]);

  const save = useCallback(
    async (step: StepResult) => {
      const before = savedRef.current?.get(step.step);
      const show = (s: StepResult) => setSaved((prev) => new Map(prev).set(s.step, s));
      show({ ...step, updatedAt: Date.now() });
      const { updatedAt: _, ...rest } = step;
      try {
        setEvaluation(node.id, await saveStep(node.id, rest));
        return true;
      } catch (err) {
        // The text stays on screen to try again, but nothing counts as accepted that isn't stored.
        show({
          ...step,
          accepted: before?.accepted ?? false,
          updatedAt: before?.updatedAt ?? step.updatedAt,
        });
        pushError(String(err), "Step not saved");
        return false;
      }
    },
    [node.id, setEvaluation, pushError],
  );

  if (!saved) return <div className="flex-1" />;
  const accepted = [...saved.values()].filter((s) => s.accepted).length;
  const def = steps[current - 1];

  return (
    <>
      <nav aria-label="Steps" className="w-72 shrink-0 overflow-y-auto border-r p-3">
        <div className="px-2 pb-3">
          <h1 className="font-semibold">{node.label}</h1>
          <p className="text-xs text-muted-foreground">
            {pathTo(nodes, node.id)
              .slice(0, -1)
              .map((n) => n.label)
              .join(" / ")}
          </p>
          <div className="mt-2 h-1.5 rounded bg-muted">
            <div
              className="h-full rounded bg-primary"
              style={{ width: `${(accepted / 24) * 100}%` }}
            />
          </div>
          <p className="mt-1 text-xs text-muted-foreground">{accepted} of 24 accepted</p>
        </div>
        <ol>
          {steps.map((d) => {
            const s = saved.get(d.step);
            const Icon = s?.accepted ? Check : s?.content.trim() ? CircleDot : Circle;
            return (
              <li key={d.step}>
                <button
                  type="button"
                  aria-current={d.step === current ? "step" : undefined}
                  onClick={() => setCurrent(d.step)}
                  className={cn(
                    "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-muted",
                    d.step === current && "bg-muted font-medium",
                  )}
                >
                  <Icon
                    className={cn(
                      "w-4 h-4 shrink-0",
                      s?.accepted ? "text-green-600" : "text-muted-foreground",
                    )}
                    aria-label={
                      s?.accepted ? "Accepted" : s?.content.trim() ? "Draft" : "Not started"
                    }
                  />
                  <span className="flex-1">
                    {d.step}. {d.title}
                  </span>
                  {changedSince(saved, d.step).length > 0 && (
                    <span className="text-xs text-amber-700 dark:text-amber-400">check</span>
                  )}
                </button>
              </li>
            );
          })}
        </ol>
      </nav>

      <StepForm
        key={def.step}
        nodeId={node.id}
        def={def}
        step={saved.get(def.step) ?? emptyStep(def.step)}
        changed={changedSince(saved, def.step)}
        onSave={save}
        onNext={() => setCurrent(Math.min(24, def.step + 1))}
      />
    </>
  );
}

function StepForm({
  nodeId,
  def,
  step,
  changed,
  onSave,
  onNext,
}: {
  nodeId: string;
  def: (typeof steps)[number];
  step: StepResult;
  changed: number[];
  onSave: (step: StepResult) => Promise<boolean>;
  onNext: () => void;
}) {
  const pushError = useErrorStore((s) => s.pushError);
  const [notes, setNotes] = useState(step.notes);
  const [draft, setDraft] = useState<string | null>(null);
  const [drafting, setDrafting] = useState(false);
  /** Goes up when the text is replaced from outside, which reloads the editor. */
  const [version, setVersion] = useState(0);
  const liveVersion = useRef(0);

  // What is on screen now, for saves that happen after a wait or while closing.
  const latest = useRef(step);
  const notesRef = useRef(notes);
  const save = (patch: Partial<StepResult>) => {
    const next = { ...latest.current, notes: notesRef.current, ...patch };
    // An edit doesn't answer "does this still hold?", so a flagged step has to be accepted again.
    if (changed.length > 0 && !patch.accepted) next.accepted = false;
    if (!next.content.trim()) next.accepted = false;
    latest.current = next;
    return onSave(next);
  };
  /** Saves what was typed in the last half second. */
  const flush = useRef(() => {});
  const saveRef = useRef(save);
  saveRef.current = save;
  useEffect(
    () => () => {
      if (notesRef.current !== latest.current.notes) saveRef.current({});
    },
    [],
  );

  const replaceWith = (content: string) => {
    save({ content });
    setDraft(null);
    liveVersion.current += 1;
    setVersion(liveVersion.current);
  };

  const askForDraft = async () => {
    setDrafting(true);
    try {
      const text = await draftStep(nodeId, def.step, notesRef.current);
      // Never write over text that is already there; offer it instead.
      flush.current();
      if (latest.current.content.trim()) setDraft(text);
      else replaceWith(text);
    } catch (err) {
      pushError(String(err), "draft");
    }
    setDrafting(false);
  };

  return (
    <div className="flex-1 min-w-0 overflow-y-auto">
      <div className="mx-auto max-w-3xl p-6 space-y-5">
        <header>
          <p className="text-xs text-muted-foreground">{def.theme}</p>
          <h2 className="text-2xl font-semibold">
            {def.step}. {def.title}
          </h2>
          <p className="mt-1 text-muted-foreground">{def.goal}</p>
        </header>

        {changed.length > 0 && (
          <p className="rounded-lg border border-amber-500/50 bg-amber-500/10 p-3 text-sm">
            Step {changed.join(" and ")} changed after you accepted this one. Check that it still
            holds, then accept it again.
          </p>
        )}

        <label className="block space-y-1 text-sm font-medium">
          What you already know
          <textarea
            rows={3}
            value={notes}
            placeholder={def.inputs}
            onChange={(e) => {
              setNotes(e.target.value);
              notesRef.current = e.target.value;
            }}
            onBlur={() => notes !== latest.current.notes && save({})}
            className="w-full rounded-md border border-input bg-background px-3 py-2 text-sm font-normal"
          />
        </label>

        <div className="flex flex-wrap items-center gap-3">
          <Button
            size="sm"
            variant="outline"
            onClick={askForDraft}
            disabled={drafting}
            className="gap-1.5"
          >
            {drafting ? (
              <Loader2 className="w-4 h-4 animate-spin" />
            ) : (
              <Sparkles className="w-4 h-4" />
            )}
            {drafting ? "Drafting..." : "Draft with AI"}
          </Button>
          <span className="text-xs text-muted-foreground">
            Builds on your profile, your evaluation and the steps you accepted before this one.
          </span>
        </div>

        {draft !== null && (
          <section aria-label="New draft" className="rounded-lg border p-4 space-y-3">
            <div className="flex items-center gap-2">
              <h3 className="flex-1 text-sm font-semibold">New draft</h3>
              <Button size="sm" variant="ghost" onClick={() => setDraft(null)}>
                Discard
              </Button>
              <Button
                size="sm"
                variant="outline"
                onClick={() => {
                  flush.current();
                  replaceWith(`${latest.current.content.trimEnd()}\n\n${draft}`);
                }}
              >
                Add below mine
              </Button>
              <Button size="sm" onClick={() => replaceWith(draft)}>
                Replace mine
              </Button>
            </div>
            <div className="max-h-80 overflow-y-auto">
              <PlateEditor key={draft} initialMarkdown={draft} readOnly />
            </div>
          </section>
        )}

        <section aria-label="Your plan" className="min-h-60 rounded-lg border">
          <PlateEditor
            key={version}
            flushRef={flush}
            initialMarkdown={step.content}
            placeholder="Write this step, or start from an AI draft..."
            // An editor that was just replaced must not save its old text over the new one.
            onSave={(content) => {
              if (version === liveVersion.current) save({ content });
            }}
          />
        </section>

        <div className="flex items-center gap-3 pb-8">
          {step.accepted && changed.length === 0 ? (
            <>
              <span className="flex items-center gap-1.5 text-sm text-green-700 dark:text-green-400">
                <Check className="w-4 h-4" /> Accepted
              </span>
              <Button size="sm" variant="ghost" onClick={() => save({ accepted: false })}>
                Reopen
              </Button>
              {def.step < 24 && (
                <Button size="sm" className="ml-auto" onClick={onNext}>
                  Next step
                </Button>
              )}
            </>
          ) : (
            <Button
              disabled={!step.content.trim()}
              onClick={async () => {
                flush.current();
                if (await save({ accepted: true })) onNext();
              }}
            >
              {changed.length > 0 ? "Accept again" : "Accept"} and continue
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
