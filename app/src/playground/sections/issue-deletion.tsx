import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { IssueDeletionContent } from "@/components/ui/issue-deletion";
import { Section } from "../kit";

export function IssueDeletionPreview() {
  return (
    <Section
      id="issue-deletion"
      title="Issue deletion"
    >
      {() => (
        <Dialog>
          <DialogTrigger asChild>
            <Button variant="danger">Delete GitHub issue</Button>
          </DialogTrigger>
          <DialogContent>
            <IssueDeletionContent
              issue={{
                repository: "example/project",
                number: 42,
                title: "Update the install guide",
              }}
              submitting={false}
              onDelete={() => {}}
            />
          </DialogContent>
        </Dialog>
      )}
    </Section>
  );
}
