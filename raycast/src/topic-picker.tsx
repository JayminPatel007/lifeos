import { Form } from "@raycast/api";
import type { Titled } from "./lifeos.ts";

const TOPICS_MAX = 5;

export function topicsProblem(ids: string[] = []): string | undefined {
  return ids.length > TOPICS_MAX ? `Choose at most ${TOPICS_MAX} Topics` : undefined;
}

export function TopicPicker({
  topics,
  ...item
}: Partial<Form.ItemProps<string[]>> & { id: string; topics: Titled[] }) {
  return (
    <Form.TagPicker title="Topics" placeholder="Optional" {...item}>
      {topics.map(({ id, title }) => (
        <Form.TagPicker.Item key={id} value={id} title={title} />
      ))}
    </Form.TagPicker>
  );
}
