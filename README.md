# XML to MySQL Converter для ГАР (Государственный адресный реестр)

Программа для конвертации XML файлов Государственного адресного реестра (ГАР) в MySQL базу данных. Автоматически определяет тип XML файлов, создает соответствующие таблицы и загружает данные с поддержкой отслеживания обработанных файлов.

## Возможности

- Автоматическое определение типа XML файлов (27 различных типов)
- Создание таблиц в MySQL с правильными типами данных
- Обработка как отдельных файлов, так и директорий с рекурсивным обходом
- Определение региона по структуре директорий (01-99)
- Отслеживание обработанных файлов для предотвращения повторной обработки
- Поддержка флага принудительной переобработки (`-f` или `--force`)
- Обработка ошибок с продолжением работы над другими файлами
- Цветной вывод прогресса в терминале

## Требования

- Rust 1.70+ (установить через [rustup](https://rustup.rs/))
- MySQL 5.7+ или MariaDB 10.3+
- Доступ к XML файлам ГАР

## Установка

1. Клонируйте репозиторий:
   ```bash
   git clone <repository-url>
   cd xml_to_mysql
   ```

2. Соберите проект:
   ```bash
   cargo build --release
   ```

3. Создайте файл `.env` на основе `.env.example`:
   ```bash
   cp .env.example .env
   ```

4. Отредактируйте `.env` файл, указав свои настройки подключения к БД

## Конфигурация

### Настройка базы данных

Отредактируйте файл `.env`:

```env
DATABASE_URL=mysql://username:password@localhost/database_name
```

### Структура директорий с XML файлами

Программа ожидает следующую структуру директорий:
```
gar/
├── 01/          # Регион 01
│   ├── AS_ADDR_OBJ_*.XML
│   ├── AS_HOUSES_*.XML
│   └── ...
├── 02/          # Регион 02
├── 03/
└── ...
```

## Использование

### Обработка директории

```bash
./target/release/xml_to_mysql /path/to/gar/directory
```

### Обработка отдельного файла

```bash
./target/release/xml_to_mysql /path/to/file.xml
```

### Принудительная переобработка

```bash
./target/release/xml_to_mysql -f /path/to/gar/directory
```

или

```bash
./target/release/xml_to_mysql --force /path/to/gar/directory
```

### Параметры командной строки

```
xml_to_mysql [-f|--force] <xml_path>

  <xml_path>    - путь к XML файлу или директории с XML файлами
  -f, --force   - принудительно переобработать уже обработанные файлы
```

## Структура базы данных

### Основные таблицы

Программа автоматически создает следующие таблицы:

- `address_objects` - Адресные объекты
- `address_object_types` - Типы адресных объектов
- `house_types` - Типы домов
- `apartment_types` - Типы квартир
- `object_levels` - Уровни объектов
- `operation_types` - Типы операций
- `param_types` - Типы параметров
- `room_types` - Типы помещений
- `normative_docs_kinds` - Виды нормативных документов
- `normative_docs_types` - Типы нормативных документов
- `add_house_types` - Типы дополнительных домов
- `houses` - Дома
- `apartments` - Квартиры
- `rooms` - Помещения
- `steads` - Земельные участки
- `carplaces` - Машиноместа
- `addr_obj_params` - Параметры адресных объектов
- `apartments_params` - Параметры квартир
- `houses_params` - Параметры домов
- `carplaces_params` - Параметры машиноместа
- `rooms_params` - Параметры помещений
- `steads_params` - Параметры земельных участков
- `addr_obj_division` - Деление адресных объектов
- `adm_hierarchy` - Административная иерархия
- `mun_hierarchy` - Муниципальная иерархия
- `normative_docs` - Нормативные документы
- `reestr_objects` - Объекты реестра
- `change_history` - История изменений

### Таблица отслеживания файлов

```sql
CREATE TABLE files (
    id INT PRIMARY KEY AUTO_INCREMENT,
    filename VARCHAR(500) UNIQUE NOT NULL,
    added TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    parsed TINYINT DEFAULT 0,
    error_message TEXT,
    last_processed DATETIME
);
```

- `parsed`: 1 - успешно обработан, -1 - ошибка, 0 - в ожидании
- `filename`: относительный путь к файлу (например: `52/AS_APARTMENTS_*.XML`)

## Лицензия

Этот проект распространяется под лицензией MIT. Подробности см. в файле [LICENSE.md](LICENSE.md).

## Вклад в проект

1. Форкните репозиторий
2. Создайте ветку для вашей функции (`git checkout -b feature/amazing-feature`)
3. Зафиксируйте изменения (`git commit -m 'Add amazing feature'`)
4. Отправьте в ветку (`git push origin feature/amazing-feature`)
5. Откройте Pull Request

## Авторы

- Разработано для конвертации данных ГАР в MySQL

## Поддержка

При возникновении проблем создайте issue в репозитории проекта.