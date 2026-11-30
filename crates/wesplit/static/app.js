(function () {
  'use strict';

  function qs(selector) {
    return document.querySelector(selector);
  }

  function showError(box, message) {
    if (!box) return;
    box.textContent = message;
    box.hidden = false;
  }

  async function api(path, options) {
    const response = await fetch(path, options);
    let data = null;
    try {
      data = await response.json();
    } catch (err) {
      data = null;
    }
    if (!response.ok) {
      const error = new Error((data && data.error) || 'Something went wrong');
      error.status = response.status;
      throw error;
    }
    return data;
  }

  function jsonOptions(method, payload) {
    return {
      method: method,
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    };
  }

  const loginForm = qs('#login-form');
  if (loginForm) {
    loginForm.addEventListener('submit', async function (event) {
      event.preventDefault();
      const errorBox = qs('#login-error');
      errorBox.hidden = true;
      const button = loginForm.querySelector('button[type="submit"]');
      button.disabled = true;
      button.textContent = 'Signing in...';
      try {
        await api(
          '/api/login',
          jsonOptions('POST', {
            username: loginForm.elements.username.value,
            password: loginForm.elements.password.value,
          })
        );
        window.location.href = '/expenses';
      } catch (err) {
        showError(errorBox, err.message);
        button.disabled = false;
        button.textContent = 'Sign in';
      }
    });
  }

  const logoutForm = qs('#logout-form');
  if (logoutForm) {
    logoutForm.addEventListener('submit', async function (event) {
      event.preventDefault();
      try {
        await api('/api/logout', { method: 'POST' });
      } catch (err) {
        // Cookie is cleared server-side even on network hiccups; redirect anyway.
      }
      window.location.href = '/login';
    });
  }

  const modal = qs('#expense-modal');
  if (!modal) return;

  const form = qs('#expense-form');
  const title = qs('#modal-title');
  const errorBox = qs('#form-error');
  const submitButton = qs('#form-submit');
  const dataElement = qs('#expenses-data');

  const expensesById = {};
  if (dataElement) {
    try {
      JSON.parse(dataElement.textContent).forEach(function (expense) {
        expensesById[expense.id] = expense;
      });
    } catch (err) {
      // Malformed embedded data: editing is unavailable, adding still works.
    }
  }

  function splitBoxes() {
    return Array.prototype.slice.call(
      form.querySelectorAll('input[name="splitWith"]')
    );
  }

  function allPeople() {
    return splitBoxes().map(function (box) {
      return box.value;
    });
  }

  function setSplit(values) {
    splitBoxes().forEach(function (box) {
      box.checked = values.indexOf(box.value) !== -1;
    });
  }

  function todayValue() {
    const now = new Date();
    const month = String(now.getMonth() + 1).padStart(2, '0');
    const day = String(now.getDate()).padStart(2, '0');
    return now.getFullYear() + '-' + month + '-' + day;
  }

  function openModal(expense) {
    errorBox.hidden = true;
    if (expense) {
      title.textContent = 'Edit Expense';
      submitButton.textContent = 'Save Changes';
      form.elements.id.value = expense.id;
      form.elements.description.value = expense.description;
      form.elements.amount.value = expense.amount;
      form.elements.date.value = expense.date;
      form.elements.paidBy.value = expense.paidBy;
      setSplit(expense.splitWith);
    } else {
      form.reset();
      title.textContent = 'Add Expense';
      submitButton.textContent = 'Add Expense';
      form.elements.id.value = '';
      form.elements.date.value = todayValue();
      setSplit(['mark', 'jim']);
    }
    modal.hidden = false;
    document.body.classList.add('modal-open');
  }

  function closeModal() {
    modal.hidden = true;
    document.body.classList.remove('modal-open');
    errorBox.hidden = true;
  }

  qs('#add-btn').addEventListener('click', function () {
    openModal(null);
  });
  qs('#modal-close').addEventListener('click', closeModal);
  modal.addEventListener('click', function (event) {
    if (event.target === modal) closeModal();
  });

  qs('#split-all').addEventListener('click', function () {
    setSplit(allPeople());
  });
  qs('#split-none').addEventListener('click', function () {
    setSplit([]);
  });

  document.querySelectorAll('.edit-btn').forEach(function (button) {
    button.addEventListener('click', function () {
      const expense = expensesById[button.getAttribute('data-id')];
      if (expense) openModal(expense);
    });
  });

  document.querySelectorAll('.delete-btn').forEach(function (button) {
    button.addEventListener('click', async function () {
      if (!window.confirm('Delete this expense?')) return;
      button.disabled = true;
      try {
        await api('/api/expenses/' + encodeURIComponent(button.getAttribute('data-id')), {
          method: 'DELETE',
        });
        window.location.reload();
      } catch (err) {
        button.disabled = false;
        window.alert(err.message);
      }
    });
  });

  form.addEventListener('submit', async function (event) {
    event.preventDefault();
    errorBox.hidden = true;
    const editingId = form.elements.id.value;
    const payload = {
      description: form.elements.description.value,
      amount: Number.parseFloat(form.elements.amount.value),
      paidBy: form.elements.paidBy.value,
      date: form.elements.date.value,
      splitWith: splitBoxes()
        .filter(function (box) {
          return box.checked;
        })
        .map(function (box) {
          return box.value;
        }),
    };
    submitButton.disabled = true;
    submitButton.textContent = editingId ? 'Saving...' : 'Adding...';
    try {
      if (editingId) {
        await api(
          '/api/expenses/' + encodeURIComponent(editingId),
          jsonOptions('PATCH', payload)
        );
      } else {
        await api('/api/expenses', jsonOptions('POST', payload));
      }
      window.location.reload();
    } catch (err) {
      showError(errorBox, err.message);
      submitButton.disabled = false;
      submitButton.textContent = editingId ? 'Save Changes' : 'Add Expense';
    }
  });
})();
