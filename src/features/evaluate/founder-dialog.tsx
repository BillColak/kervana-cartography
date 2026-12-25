import { type FounderProfile, saveFounderProfile } from "@/actions/evaluate";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { useErrorStore } from "@/lib/error-store";
import { useEvaluateStore } from "@/lib/evaluate-store";
import { useState } from "react";

const LISTS = [
  ["technicalSkills", "What can you build or do?", "One per line, e.g. TypeScript and Rust"],
  [
    "domainExpertise",
    "Which fields do you know from the inside?",
    "One per line, e.g. two years in a pharmacy",
  ],
  [
    "unfairAdvantages",
    "What do you have that others can't easily get?",
    "One per line, e.g. an audience, a licence, a supplier",
  ],
] as const;

const CHOICES = [
  [
    "availableCapital",
    "Money you can put in",
    ["Bootstrapped", "Under $10k", "$10k-50k", "$50k-250k", "Over $250k"],
  ],
  ["timeCommitment", "Time", ["Side project", "Part-time", "Full-time"]],
  ["riskTolerance", "Risk", ["Conservative", "Moderate", "Aggressive"]],
] as const;

const EMPTY: FounderProfile = {
  technicalSkills: [],
  domainExpertise: [],
  unfairAdvantages: [],
  availableCapital: "Bootstrapped",
  timeCommitment: "Side project",
  teamSize: 1,
  riskTolerance: "Moderate",
};

export function FounderDialog({ onClose }: { onClose: () => void }) {
  const { founder, setFounder } = useEvaluateStore();
  const pushError = useErrorStore((s) => s.pushError);
  const [profile, setProfile] = useState<FounderProfile>(founder ?? EMPTY);
  const set = (patch: Partial<FounderProfile>) => setProfile((p) => ({ ...p, ...patch }));

  const save = async () => {
    const tidy = { ...profile };
    for (const [key] of LISTS) tidy[key] = profile[key].map((l) => l.trim()).filter(Boolean);
    try {
      await saveFounderProfile(tidy);
      setFounder(tidy);
      onClose();
    } catch (err) {
      pushError(String(err), "Profile not saved");
    }
  };

  const field = "w-full rounded-md border border-input bg-background px-3 py-2 text-sm";
  return (
    <Dialog open onOpenChange={onClose}>
      <DialogContent className="max-h-[90vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle>Your profile</DialogTitle>
          <DialogDescription>
            Used for every niche. It is stored on this computer and sent to your AI provider when
            you run an analysis. Analyses you already ran don't change until you run them again.
          </DialogDescription>
        </DialogHeader>
        <div className="space-y-4">
          {LISTS.map(([key, label, placeholder]) => (
            <label key={key} className="block space-y-1 text-sm font-medium">
              {label}
              <textarea
                rows={2}
                placeholder={placeholder}
                value={profile[key].join("\n")}
                onChange={(e) => set({ [key]: e.target.value.split("\n") })}
                className={`${field} font-normal`}
              />
            </label>
          ))}
          <div className="grid grid-cols-2 gap-3">
            {CHOICES.map(([key, label, options]) => (
              <label key={key} className="block space-y-1 text-sm font-medium">
                {label}
                <select
                  value={profile[key]}
                  onChange={(e) => set({ [key]: e.target.value })}
                  className={`${field} font-normal h-9 py-1`}
                >
                  {options.map((o) => (
                    <option key={o} className="bg-background">
                      {o}
                    </option>
                  ))}
                </select>
              </label>
            ))}
            <label className="block space-y-1 text-sm font-medium">
              People on the team
              <Input
                type="number"
                min={1}
                value={profile.teamSize}
                onChange={(e) => set({ teamSize: Math.max(1, e.target.valueAsNumber || 1) })}
              />
            </label>
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button onClick={save}>Save</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
