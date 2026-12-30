import React, { useState, type KeyboardEvent } from 'react';
import { useBusy } from '../hooks/useBusy';

interface InlineAddProps {
  placeholder: string;
  onAdd: (text: string) => Promise<void>;
}

const InlineAdd: React.FC<InlineAddProps> = ({ placeholder, onAdd }) => {
  const [text, setText] = useState('');
  const { isBusy, run } = useBusy();

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>): void => {
    if (event.key === 'Escape') setText('');
    if (event.key !== 'Enter' || !text.trim()) return;
    void run(async () => {
      await onAdd(text.trim());
      setText('');
    });
  };

  return (
    <div className="todo-item inline-add-todo">
      <div className="todo-checkbox">
        <div className="checkbox-placeholder"></div>
      </div>
      <input
        type="text"
        className="todo-add-input"
        value={text}
        onChange={event => setText(event.target.value)}
        onKeyDown={onKeyDown}
        placeholder={placeholder}
        disabled={isBusy}
      />
      <div className="todo-actions"></div>
    </div>
  );
};

export default InlineAdd;
