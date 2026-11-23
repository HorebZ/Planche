import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import {
  AddExistingItemContent,
  RemoveFromProjectContent,
} from "@/components/ui/project-membership";
import { Row, Section } from "../kit";

export function ProjectMembershipPreview() {
  return (
    <Section
      id="project-membership"
      title="Project membership"
    >
      {() => (
        <Row>
          <Dialog>
            <DialogTrigger asChild>
              <Button>Add existing item</Button>
            </DialogTrigger>
            <DialogContent>
              <AddExistingItemContent
                source="example/project"
                query="install"
                onSource={() => {}}
                onQuery={() => {}}
                lookup={() => {}}
                results={[
                  {
                    id: "id",
                    kind: "issue",
                    repository: "example/project",
                    number: 42,
                    title: "Update the install guide",
                    url: "https://github.com/example/project/issues/42",
                  },
                ]}
                selected="id"
                onSelect={() => {}}
                present
                status="ready"
                options={[{ id: "ready", name: "Ready", color: "BLUE" }]}
                onStatus={() => {}}
                searching={false}
                submitting={false}
                onAdd={() => {}}
              />
            </DialogContent>
          </Dialog>
          <Dialog>
            <DialogTrigger asChild>
              <Button variant="danger">Remove from Project</Button>
            </DialogTrigger>
            <DialogContent>
              <RemoveFromProjectContent
                reference="example/project #42"
                project="Release"
                removing={false}
                onRemove={() => {}}
              />
            </DialogContent>
          </Dialog>
        </Row>
      )}
    </Section>
  );
}
