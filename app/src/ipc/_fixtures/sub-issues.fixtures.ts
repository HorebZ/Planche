import type { RelatedIssue } from "../bindings.types";

export function relatedIssue(number: number, title: string): RelatedIssue {
  const repository = "planche/app";

  return {
    id: `I_${number}`,
    title,
    number,
    repository,
    url: `https://github.com/${repository}/issues/${number}`,
  };
}
