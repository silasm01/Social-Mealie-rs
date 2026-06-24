// Auto-format PIN input
document.getElementById('pin').addEventListener('input', (e) => {
    e.target.value = e.target.value.replace(/\D/g, '');
});