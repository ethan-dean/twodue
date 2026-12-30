import React, { useState, type FormEvent } from 'react';
import { useSubmit } from '../hooks/useSubmit';
import Modal from './Modal';

export interface CreateModalText {
  title: string;
  label: string;
  placeholder: string;
  lengthMax: number;
}

interface CreateModalProps {
  text: CreateModalText;
  onClose: () => void;
  onCreate: (name: string) => Promise<void>;
}

const CreateModal: React.FC<CreateModalProps> = ({ text, onClose, onCreate }) => {
  const [name, setName] = useState('');
  const { isSubmitting, error, submit } = useSubmit();

  const onSubmit = (event: FormEvent<HTMLFormElement>): void => {
    event.preventDefault();
    if (!name.trim()) return;
    void submit(async () => {
      await onCreate(name.trim());
      onClose();
    });
  };

  return (
    <Modal title={text.title} onClose={onClose}>
      <form onSubmit={onSubmit}>
        <div className="modal-body">
          {error && <div className="error-message">{error}</div>}
          <div className="form-group">
            <label htmlFor="create-name">{text.label}</label>
            <input
              id="create-name"
              type="text"
              placeholder={text.placeholder}
              value={name}
              onChange={event => setName(event.target.value)}
              onKeyDown={event => event.key === 'Escape' && onClose()}
              maxLength={text.lengthMax}
              autoFocus
            />
          </div>
        </div>
        <div className="modal-footer">
          <button type="button" className="btn-secondary" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="btn-primary" disabled={isSubmitting || !name.trim()}>
            {isSubmitting ? 'Creating...' : 'Create'}
          </button>
        </div>
      </form>
    </Modal>
  );
};

export default CreateModal;
