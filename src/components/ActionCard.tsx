import type { ActionProposal } from "../types";

interface ActionCardProps {
  proposal: ActionProposal;
  busy: boolean;
  onConfirm: (id: string) => void;
  onCancel: (id: string) => void;
}

export function ActionCard({
  proposal,
  busy,
  onConfirm,
  onCancel,
}: ActionCardProps) {
  return (
    <div className="action-card">
      <div className="action-copy">
        <span className="action-kind">
          {proposal.kind === "addTodo" ? "Add to-do" : "Add reminder"}
        </span>
        <strong>{proposal.title}</strong>
        {proposal.kind === "addReminder" ? (
          <span className="action-detail">{proposal.label}</span>
        ) : null}
      </div>
      <div className="action-buttons">
        <button
          type="button"
          className="secondary-button"
          disabled={busy}
          onClick={() => onCancel(proposal.id)}
        >
          Cancel
        </button>
        <button
          type="button"
          className="primary-text-button"
          disabled={busy}
          onClick={() => onConfirm(proposal.id)}
        >
          Confirm
        </button>
      </div>
    </div>
  );
}
