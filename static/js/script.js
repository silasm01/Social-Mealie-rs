// Theme management
// function toggleTheme() {
//     const html = document.documentElement;
//     const currentTheme = html.getAttribute('data-theme');
//     const newTheme = currentTheme === 'dark' ? 'light' : 'dark';

//     html.setAttribute('data-theme', newTheme);
//     localStorage.setItem('theme', newTheme);

//     // Update icon
//     document.getElementById('themeIcon').textContent = newTheme === 'dark' ? '☀' : '☾';
// }

document.addEventListener("DOMContentLoaded", () => {

    // Load saved theme on page load
    function loadTheme() {
        const savedTheme = localStorage.getItem('theme') || 'light';
        document.documentElement.setAttribute('data-theme', savedTheme);
        document.getElementById('themeIcon').textContent = savedTheme === 'dark' ? '☀' : '☾';
    }

    // Load theme immediately
    loadTheme();

});