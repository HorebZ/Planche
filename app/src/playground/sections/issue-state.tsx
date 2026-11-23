import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { IssueStateContent, IssueStatusMappingContent } from "@/components/ui/issue-state";
import { Section } from "../kit";

export function IssueStatePreview() {
  return (
    <Section
      id="issue-state"
      title="Issue state"
    >
      {() => (
        <>
          {(["open", "closed"] as const).map((state) => (
            <Dialog key={state}>
              <DialogTrigger asChild>
                <Button>{state === "open" ? "Close issue" : "Reopen issue"}</Button>
              </DialogTrigger>
              <DialogContent>
                <IssueStateContent
                  state={state}
                  submitting={false}
                  onChange={() => {}}
                />
              </DialogContent>
            </Dialog>
          ))}
          <Dialog>
            <DialogTrigger asChild>
              <Button>Issue state mapping</Button>
            </DialogTrigger>
            <DialogContent>
              <IssueStatusMappingContent
                fields={[
                  {
                    id: "status",
                    name: "Status",
                    data_type: "SINGLE_SELECT",
                    options: [{ id: "done", name: "Done", color: "GREEN" }],
                  },
                ]}
                entries={[{ field_id: "status", option_id: "done", target: "completed" }]}
                loading={false}
                saving={false}
                onChange={() => {}}
                onSave={() => {}}
              />
            </DialogContent>
          </Dialog>
        </>
      )}
    </Section>
  );
}
