export const data: { id: number; name: string; tags: string[]; inner: { ok: boolean }; extra: string | null } = {
  id: 7,
  name: "n",
  tags: ["a", "b"],
  inner: { ok: true },
  extra: null,
};
export function bump(): void {
  data.id += 1;
  data.tags.push("c");
}
