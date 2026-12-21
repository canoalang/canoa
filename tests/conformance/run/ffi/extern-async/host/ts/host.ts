export async function loadNote(id: number): Promise<string | undefined> {
  return id === 0 ? undefined : `note ${id}`;
}
