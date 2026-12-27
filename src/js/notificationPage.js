/**
 * 通知页面逻辑
 */
(function() {
  const BbList = document.getElementById('Bb-LieBiao');

  async function loadNotifications() {
    try {
      const notifications = await window.electronAPI.dialog.fetchNotifications();

      if (!notifications || notifications.length === 0) {
        BbList.innerHTML = '<p class="notice-empty">暂无通知</p>';
        return;
      }

      BbList.innerHTML = '';

      notifications.forEach((notification, index) => {
        const item = document.createElement('div');
        item.className = 'notice-item';
        item.style.animationDelay = `${index * 0.1}s`;

        let html = `<div class="notice-title">${escapeHtml(notification.title)}</div>`;
        html += `<div class="notice-text">${escapeHtml(notification.text)}</div>`;

        if (notification.link) {
          html += `<a href="${escapeHtml(notification.link)}" class="notice-link" target="_blank" rel="noopener">相关链接</a>`;
        }

        item.innerHTML = html;
        BbList.appendChild(item);
      });
    } catch (error) {
      BbList.innerHTML = '<p class="notice-empty">通知加载失败</p>';
    }
  }

  function escapeHtml(text) {
    if (!text) return '';
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
  }

  window.NotificationPage = {
    load: loadNotifications
  };
})();
