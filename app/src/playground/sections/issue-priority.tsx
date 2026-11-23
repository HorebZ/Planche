import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { IssuePriorityHeading, IssuePrioritySource } from "@/components/ui/issue-priority";
import type { PrioritySource } from "@/ipc/bindings.types";
import { Section } from "../kit";

const project: PrioritySource = {
  owner: "Release",
  can_update: true,
  pending: false,
  fields: [
    {
      id: "F_priority",
      name: "Priority",
      selected: "O_high",
      options: [
        { id: "O_high", name: "High", color: "RED" },
        { id: "O_low", name: "Low", color: "BLUE" },
      ],
    },
  ],
};

export function IssuePriorityPreview() {
  return (
    <Section
      id="issue-priority"
      title="Issue priority"
    >
      {() => (
        <Dialog>
          <DialogTrigger asChild>
            <Button>Issue priority</Button>
          </DialogTrigger>
          <DialogContent>
            <IssuePriorityHeading />
            <IssuePrioritySource
              scope="Project"
              source={project}
              loading={false}
              saving={false}
              unavailable="Project unavailable."
              onSave={() => {}}
            />
            <IssuePrioritySource
              scope="Organization"
              source={{ owner: "Example", can_update: false, pending: false, fields: [] }}
              loading={false}
              saving={false}
              unavailable="Organization unavailable."
              onSave={() => {}}
            />
          </DialogContent>
        </Dialog>
      )}
    </Section>
  );
}
