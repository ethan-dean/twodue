import React from 'react';
import { Check, X } from 'lucide-react';
import type { InlineEdit } from '../hooks/useInlineEdit';

interface EditWithButtonsProps {
  edit: InlineEdit;
  className: string;
  iconSize: number;
}

const EditWithButtons: React.FC<EditWithButtonsProps> = ({ edit, className, iconSize }) => (
  <div className={className}>
    <input
      type="text"
      value={edit.draft}
      onChange={event => edit.change(event.target.value)}
      onKeyDown={edit.onKeyDown}
      autoFocus
    />
    <button className="btn-icon" onClick={edit.finish}>
      <Check size={iconSize} />
    </button>
    <button className="btn-icon" onClick={edit.cancel}>
      <X size={iconSize} />
    </button>
  </div>
);

export default EditWithButtons;
