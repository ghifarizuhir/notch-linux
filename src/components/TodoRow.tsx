import { Trash2 } from "lucide-react";
import type { Todo } from "../types";

interface TodoRowProps {
  todo: Todo;
  onToggle: (id: number, done: boolean) => void;
  onDelete: (id: number) => void;
}

export function TodoRow({ todo, onToggle, onDelete }: TodoRowProps) {
  return (
    <div className={`todo-row${todo.done ? " done" : ""}`}>
      <input
        type="checkbox"
        className="todo-check"
        aria-label={todo.title}
        checked={todo.done}
        onChange={() => onToggle(todo.id, !todo.done)}
      />
      <span className="todo-title">{todo.title}</span>
      <button
        type="button"
        className="row-action"
        aria-label={`Delete ${todo.title}`}
        onClick={() => onDelete(todo.id)}
      >
        <Trash2 size={13} aria-hidden="true" />
      </button>
    </div>
  );
}
