import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { IssuePublicationForm } from "@/components/ui/issue-publication";
import type { PublicationOutcome } from "@/ipc/bindings.types";
import { Row, Section } from "../kit";

const issue = { id: "issue", url: "https://github.com/example/project/issues/42" };

function Preview({
  label,
  converting,
  busy,
  outcome,
}: {
  label: string;
  converting?: boolean;
  busy?: boolean;
  outcome?: PublicationOutcome;
}) {
  const [fields, setFields] = useState({
    repository: "example/project",
    title: "Update the install guide",
    body: "Document the new update flow.",
  });

  return (
    <Dialog>
      <DialogTrigger asChild>
        <Button variant="secondary">{label}</Button>
      </DialogTrigger>
      <DialogContent>
        <IssuePublicationForm
          converting={converting}
          fields={fields}
          onFieldsChange={setFields}
          busy={busy}
          outcome={outcome}
          canAdd
          onSubmit={() => {}}
          onAdd={() => {}}
          onClear={() => {}}
          onOpenGitHub={() => {}}
        />
      </DialogContent>
    </Dialog>
  );
}

export function IssuePublicationSection() {
  return (
    <Section
      id="issue-publication"
      title="Issue publication"
    >
      {() => (
        <Row>
          <Preview label="New issue" />
          <Preview
            label="Convert draft"
            converting
          />
          <Preview
            label="Waiting for GitHub"
            busy
          />
          <Preview
            label="Published"
            outcome={{ status: "published", issue, added: false }}
          />
          <Preview
            label="Add failed"
            outcome={{ status: "add_failed", issue, message: "The Project refused the addition." }}
          />
          <Preview
            label="Issue form required"
            outcome={{
              status: "refused",
              message: "This repository requires an issue form.",
              github_url: "https://github.com/example/project/issues/new/choose",
            }}
          />
          <Preview
            label="Uncertain"
            outcome={{ status: "uncertain", message: "Check GitHub before trying again." }}
          />
        </Row>
      )}
    </Section>
  );
}
