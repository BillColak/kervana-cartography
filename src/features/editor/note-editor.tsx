import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { PlateEditor } from "@/features/editor/plate-editor";
import { addNode, saveNode, spotUnder } from "@/lib/node-actions";
import { countWords, wikiLinks } from "@/lib/notes";
import { useStore } from "@/lib/store";
import { childLevel, pathTo } from "@/lib/tree";
import type { CompetitionLevel, MarketNodeData, ResearchStatus } from "@/types/market";
import { Link2, Plus, X } from "lucide-react";
import { useState } from "react";

export function NoteEditor() {
  const node = useStore((s) => s.nodes.find((n) => n.id === s.selectedNodeId));
  if (!node) {
    return (
      <div className="flex items-center justify-center h-full text-muted-foreground">
        Select a niche to edit
      </div>
    );
  }
  // The key gives every node a fresh editor, so one note's text can't end up in another.
  return <NodeForm key={node.id} node={node} />;
}

function NodeForm({ node }: { node: MarketNodeData }) {
  const { nodes, selectNode } = useStore();
  const [saving, setSaving] = useState<"saved" | "saving" | "failed">("saved");
  const [dragScore, setDragScore] = useState<number | null>(null);
  const score = dragScore ?? node.validationScore ?? null;
  const path = pathTo(nodes, node.id);

  return (
    <div className="h-full flex flex-col bg-background border-l">
      <div className="p-3 border-b">
        <div className="flex flex-wrap items-center gap-1 text-xs text-muted-foreground mb-1">
          {path.slice(0, -1).map((n) => (
            <span key={n.id} className="flex items-center gap-1">
              <button
                type="button"
                className="hover:text-foreground hover:underline"
                onClick={() => selectNode(n.id)}
              >
                {n.label}
              </button>
              /
            </span>
          ))}
        </div>
        <div className="flex items-start justify-between gap-2">
          <div className="flex items-start gap-2 min-w-0 flex-1">
            <div
              className="w-3 h-3 mt-2 rounded-full shrink-0"
              style={{ backgroundColor: node.color }}
            />
            <div className="min-w-0 flex-1">
              <NameField node={node} />
              <span className="text-xs text-muted-foreground capitalize px-1">
                {node.level.replace("-", " ")}
              </span>
            </div>
          </div>
          <Button
            onClick={() => selectNode(null)}
            variant="ghost"
            size="sm"
            className="h-7 px-2"
            aria-label="Close editor"
          >
            <X className="w-4 h-4" />
          </Button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto">
        <div className="p-4 space-y-4 border-b bg-muted/40">
          <ListField
            label="Tags"
            placeholder="Add tag..."
            badges
            items={node.tags}
            onChange={(tags) => saveNode(node.id, { tags })}
          />
          <ListField
            label="Pain Points"
            placeholder="Add pain point..."
            items={node.painPoints}
            onChange={(painPoints) => saveNode(node.id, { painPoints })}
          />
          <ListField
            label="Target Audiences"
            placeholder="Add audience..."
            items={node.audiences}
            onChange={(audiences) => saveNode(node.id, { audiences })}
          />

          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-2">
              <Label>Research Status</Label>
              <Select
                value={node.researchStatus}
                onValueChange={(v) => saveNode(node.id, { researchStatus: v as ResearchStatus })}
              >
                <SelectTrigger aria-label="Research Status">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="not-started">Not Started</SelectItem>
                  <SelectItem value="in-progress">In Progress</SelectItem>
                  <SelectItem value="complete">Complete</SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div className="space-y-2">
              <Label>Competition Level</Label>
              <Select
                value={node.competition ?? ""}
                onValueChange={(v) =>
                  v && saveNode(node.id, { competition: v as CompetitionLevel })
                }
              >
                <SelectTrigger aria-label="Competition Level">
                  <SelectValue placeholder="Not set" />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="low">Low</SelectItem>
                  <SelectItem value="medium">Medium</SelectItem>
                  <SelectItem value="high">High</SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <Label>Validation Score</Label>
              <span className="text-sm font-medium">
                {score === null ? "Not scored" : `${score}/100`}
              </span>
            </div>
            <Slider
              value={[score ?? 0]}
              onValueChange={([v]) => setDragScore(v)}
              onValueCommit={([v]) => {
                setDragScore(null);
                saveNode(node.id, { validationScore: v });
              }}
              max={100}
              step={1}
            />
          </div>
        </div>

        <div className="px-4 pt-4 pb-1">
          <Label>Notes</Label>
        </div>
        <div className="min-h-[300px]">
          <PlateEditor
            initialMarkdown={node.markdown}
            onDirty={() => setSaving("saving")}
            onSave={async (markdown) =>
              setSaving((await saveNode(node.id, { markdown })) ? "saved" : "failed")
            }
          />
        </div>
        <NoteLinks node={node} />
      </div>

      <div className="flex items-center gap-3 px-4 py-2 text-xs text-muted-foreground border-t">
        {saving === "failed" ? (
          <span role="alert" className="font-medium text-red-600 dark:text-red-400">
            Note not saved. Change something to try again.
          </span>
        ) : (
          <span>{saving === "saving" ? "Saving..." : "Note saved"}</span>
        )}
        <span>{countWords(node.markdown)} words</span>
      </div>
    </div>
  );
}

function NameField({ node }: { node: MarketNodeData }) {
  const [name, setName] = useState(node.label);
  const save = () => {
    const label = name.trim();
    if (!label) setName(node.label);
    else if (label !== node.label) saveNode(node.id, { label });
  };
  return (
    <input
      aria-label="Name"
      value={name}
      onChange={(e) => setName(e.target.value)}
      onBlur={save}
      onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      className="w-full rounded px-1 py-0.5 font-semibold text-sm bg-transparent hover:bg-muted focus:bg-muted focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
    />
  );
}

function ListField({
  label,
  placeholder,
  items,
  badges,
  onChange,
}: {
  label: string;
  placeholder: string;
  items: string[];
  badges?: boolean;
  onChange: (items: string[]) => void;
}) {
  const [draft, setDraft] = useState("");
  const add = () => {
    const item = draft.trim();
    if (!item) return;
    if (!items.includes(item)) onChange([...items, item]);
    setDraft("");
  };
  const removeButton = (item: string) => (
    <button
      type="button"
      aria-label={`Remove ${item}`}
      onClick={() => onChange(items.filter((i) => i !== item))}
      className="rounded p-0.5 hover:bg-foreground/10"
    >
      <X className="w-3 h-3" />
    </button>
  );

  return (
    <div className="space-y-2">
      <Label>{label}</Label>
      <ul className={badges ? "flex flex-wrap gap-1.5" : "space-y-1"}>
        {items.map((item) =>
          badges ? (
            <li key={item}>
              <Badge variant="secondary" className="gap-1">
                {item}
                {removeButton(item)}
              </Badge>
            </li>
          ) : (
            <li key={item} className="flex items-start gap-2 text-sm">
              <span className="flex-1">{item}</span>
              {removeButton(item)}
            </li>
          ),
        )}
      </ul>
      <div className="flex gap-2">
        <Input
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && add()}
          placeholder={placeholder}
          className="flex-1"
        />
        <Button size="sm" onClick={add} disabled={!draft.trim()} aria-label={`Add to ${label}`}>
          <Plus className="w-4 h-4" />
        </Button>
      </div>
    </div>
  );
}

/** Where this note's [[links]] go, and which notes link here. */
function NoteLinks({ node }: { node: MarketNodeData }) {
  const { nodes, selectNode } = useStore();
  const byName = new Map(nodes.map((n) => [n.label.toLowerCase(), n]));
  const outgoing = wikiLinks(node.markdown);
  const self = node.label.toLowerCase();
  const incoming = nodes.filter(
    (n) => n.id !== node.id && wikiLinks(n.markdown).some((name) => name.toLowerCase() === self),
  );

  return (
    <div className="p-4 border-t space-y-3 text-sm">
      <Label className="flex items-center gap-1.5">
        <Link2 className="w-3.5 h-3.5" /> Links
      </Label>
      {outgoing.length === 0 && incoming.length === 0 && (
        <p className="text-xs text-muted-foreground">
          Type [[name of a niche]] in the note to link to it.
        </p>
      )}
      {outgoing.length > 0 && (
        <div className="flex flex-wrap gap-1.5">
          {outgoing.map((name) => {
            const target = byName.get(name.toLowerCase());
            return target ? (
              <LinkChip key={name} onClick={() => selectNode(target.id)}>
                {target.label}
              </LinkChip>
            ) : (
              <LinkChip
                key={name}
                missing
                onClick={() =>
                  addNode({
                    label: name,
                    level: childLevel(node.level),
                    color: node.color,
                    parentId: node.id,
                    ...spotUnder(node),
                  })
                }
              >
                Create {name}
              </LinkChip>
            );
          })}
        </div>
      )}
      {incoming.length > 0 && (
        <div>
          <p className="text-xs text-muted-foreground mb-1">Linked from</p>
          <div className="flex flex-wrap gap-1.5">
            {incoming.map((n) => (
              <LinkChip key={n.id} onClick={() => selectNode(n.id)}>
                {n.label}
              </LinkChip>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

function LinkChip({
  missing,
  onClick,
  children,
}: { missing?: boolean; onClick: () => void; children: React.ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={`rounded-md border px-2 py-0.5 text-xs hover:bg-muted ${missing ? "border-dashed text-muted-foreground" : ""}`}
    >
      {children}
    </button>
  );
}
