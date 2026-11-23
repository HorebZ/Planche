import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { SubIssueList, SubIssuePickerForm, SubIssuesSection } from "@/components/ui/sub-issues";
import { Section } from "../kit";

const parent = {
  id: "parent",
  title: "Plan the rollout",
  repository: "example/project",
  number: 42,
  url: "https://github.com/example/project/issues/42",
};
const child = {
  ...parent,
  id: "child",
  title: "Update the install guide",
  number: 43,
  url: "https://github.com/example/project/issues/43",
};

export function SubIssuesPreview() {
  return (
    <Section
      id="sub-issues"
      title="Sub-issues"
    >
      {() => (
        <SubIssuesSection
          expanded
          onToggle={() => {}}
          summary={{ completed: 1, total: 2 }}
        >
          <SubIssueList
            parent={parent}
            issues={[child]}
            total={2}
            hasMore={false}
            editable
            busy={false}
            onMore={() => {}}
            onOpen={() => {}}
            onMove={() => {}}
            onDetach={() => {}}
            actions={
              <Dialog>
                <DialogTrigger asChild>
                  <Button size="sm">Add existing sub-issue</Button>
                </DialogTrigger>
                <DialogContent>
                  <SubIssuePickerForm
                    url={child.url}
                    onUrlChange={() => {}}
                    parent="other"
                    candidate={{ issue: child, parent }}
                    pending={false}
                    onLookup={() => {}}
                    onAttach={() => {}}
                  />
                </DialogContent>
              </Dialog>
            }
          />
        </SubIssuesSection>
      )}
    </Section>
  );
}
