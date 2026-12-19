type Node = { label: string; child?: Node | null };
export const root: Node = { label: "root", child: { label: "leaf", child: null } };
