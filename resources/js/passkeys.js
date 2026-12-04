const csrf = document.querySelector('meta[name="csrf-token"]')?.content ?? '';

function base64urlToBuffer(value) {
    const normalized = value.replace(/-/g, '+').replace(/_/g, '/');
    const padded = normalized + '='.repeat((4 - (normalized.length % 4)) % 4);
    const binary = atob(padded);
    const bytes = new Uint8Array(binary.length);

    for (let index = 0; index < binary.length; index += 1) {
        bytes[index] = binary.charCodeAt(index);
    }

    return bytes.buffer;
}

function bufferToBase64url(value) {
    const bytes = new Uint8Array(value);
    let binary = '';

    for (const byte of bytes) {
        binary += String.fromCharCode(byte);
    }

    return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function decodeCreationOptions(options) {
    const publicKey = options.publicKey;
    publicKey.challenge = base64urlToBuffer(publicKey.challenge);
    publicKey.user.id = base64urlToBuffer(publicKey.user.id);

    if (publicKey.excludeCredentials) {
        publicKey.excludeCredentials = publicKey.excludeCredentials.map((credential) => ({
            ...credential,
            id: base64urlToBuffer(credential.id),
        }));
    }

    return options;
}

function decodeRequestOptions(options) {
    const publicKey = options.publicKey;
    publicKey.challenge = base64urlToBuffer(publicKey.challenge);

    if (publicKey.allowCredentials) {
        publicKey.allowCredentials = publicKey.allowCredentials.map((credential) => ({
            ...credential,
            id: base64urlToBuffer(credential.id),
        }));
    }

    return options;
}

function encodeCredential(credential) {
    const response = credential.response;
    const encoded = {
        id: credential.id,
        rawId: bufferToBase64url(credential.rawId),
        type: credential.type,
        clientExtensionResults: credential.getClientExtensionResults(),
    };

    if ('attestationObject' in response) {
        encoded.response = {
            clientDataJSON: bufferToBase64url(response.clientDataJSON),
            attestationObject: bufferToBase64url(response.attestationObject),
            transports: response.getTransports ? response.getTransports() : [],
        };
    } else {
        encoded.response = {
            clientDataJSON: bufferToBase64url(response.clientDataJSON),
            authenticatorData: bufferToBase64url(response.authenticatorData),
            signature: bufferToBase64url(response.signature),
            userHandle: response.userHandle ? bufferToBase64url(response.userHandle) : null,
        };
    }

    return encoded;
}

async function postJson(url, body = {}) {
    const response = await fetch(url, {
        method: 'POST',
        credentials: 'same-origin',
        headers: {
            'Content-Type': 'application/json',
            Accept: 'application/json',
            'X-CSRF-TOKEN': csrf,
        },
        body: JSON.stringify(body),
    });

    const text = await response.text();
    const payload = text ? JSON.parse(text) : {};

    if (!response.ok) {
        const error = new Error(payload.message ?? payload.error ?? 'Something went wrong.');
        error.payload = payload;
        throw error;
    }

    return payload;
}

// A failed ceremony surfaces as a DOMException whose message is a generic
// catch-all, so the name is the only signal a person can act on.
const credentialErrors = {
    NotAllowedError:
        'The passkey request was dismissed or timed out. Finish the prompt from whichever passkey provider answers it: the browser, the operating system, or a password manager such as Bitwarden, which opens its own window that has to be unlocked and confirmed first.',
    InvalidStateError: 'That authenticator already stores this passkey.',
    NotSupportedError: 'That authenticator cannot store a passkey. It has to be discoverable and verify the user.',
    ConstraintError: 'That authenticator cannot satisfy the passkey requirements.',
    SecurityError: 'The browser refused a passkey for this address. The configured passkey domain does not match it.',
    AbortError: 'The passkey request was cancelled.',
    UnknownError: 'The authenticator failed. Try again or use another device.',
};

function showError(target, error) {
    if (!target) {
        return;
    }

    target.textContent = credentialErrors[error?.name] ?? error?.message ?? 'Something went wrong.';
    target.classList.remove('hidden');
}

function clearError(target) {
    if (target) {
        target.textContent = '';
        target.classList.add('hidden');
    }
}

function passkeysAvailable() {
    return Boolean(window.PublicKeyCredential && navigator.credentials);
}

async function registerWithPasskey(name) {
    if (!passkeysAvailable()) {
        throw new Error('This browser does not support passkeys.');
    }

    const options = await postJson('/webauthn/register/options', { name });
    const credential = await navigator.credentials.create(decodeCreationOptions(options));

    if (!credential) {
        throw new Error('The passkey was not created.');
    }

    await postJson('/webauthn/register/verify', encodeCredential(credential));
    window.location.assign('/dashboard');
}

async function addPasskey() {
    if (!passkeysAvailable()) {
        throw new Error('This browser does not support passkeys.');
    }

    const options = await postJson('/webauthn/passkeys/options');
    const credential = await navigator.credentials.create(decodeCreationOptions(options));

    if (!credential) {
        throw new Error('The passkey was not created.');
    }

    await postJson('/webauthn/passkeys/verify', encodeCredential(credential));
    window.location.reload();
}

async function loginWithPasskey() {
    if (!passkeysAvailable()) {
        throw new Error('This browser does not support passkeys.');
    }

    const options = await postJson('/webauthn/login/options');
    const credential = await navigator.credentials.get(decodeRequestOptions(options));

    if (!credential) {
        throw new Error('The passkey was not used.');
    }

    await postJson('/webauthn/login/verify', encodeCredential(credential));
    window.location.assign('/dashboard');
}

document.addEventListener('DOMContentLoaded', () => {
    const login = document.querySelector('#passkey-login');
    const loginError = document.querySelector('#login-error');

    login?.addEventListener('click', async () => {
        clearError(loginError);

        try {
            await loginWithPasskey();
        } catch (error) {
            showError(loginError, error);
        }
    });

    const register = document.querySelector('#register-form');
    const registerError = document.querySelector('#register-error');

    register?.addEventListener('submit', async (event) => {
        event.preventDefault();
        clearError(registerError);

        try {
            const name = register.querySelector('input[name="name"]').value.trim();
            await registerWithPasskey(name);
        } catch (error) {
            showError(registerError, error);
        }
    });

    const add = document.querySelector('#add-passkey');
    const addError = document.querySelector('#passkey-error');

    add?.addEventListener('click', async () => {
        clearError(addError);

        try {
            await addPasskey();
        } catch (error) {
            showError(addError, error);
        }
    });
});
