import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { IssueLabelsContent } from "@/components/ui/issue-labels";
import { Section } from "../kit";

const labels = [
  { id: "L_bug", name: "bug", color: "d73a4a" },
  { id: "L_docs", name: "documentation", color: "0075ca" },
];

export function IssueLabelsPreview() {
  return (
    <Section
      id="issue-labels"
      title="Issue labels"
    >
      {() => (
        <Dialog>
          <DialogTrigger asChild>
            <Button>Edit labels</Button>
          </DialogTrigger>
          <DialogContent>
            <IssueLabelsContent
              current={labels.slice(0, 1)}
              catalog={labels}
              loading={false}
              saving={false}
              onSave={() => {}}
            />
          </DialogContent>
        </Dialog>
      )}
    </Section>
  );
}
